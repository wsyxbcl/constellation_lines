# M7 Render-Coordinate Star Matching Design

## Summary

M7 adds the real matched-star residual data path. The solver will evaluate
plausible tetra3 centroid coordinate orders, map matched stars into render-image
top-left pixel coordinates only when the residual sanity gate supports that
interpretation, write those stars into `annotation.json`, compute
global-projection residual diagnostics, and prepare reliable TPS control counts
when the residual sanity gate passes.

M7 does not require real-sample TPS correction to be applied. If TPS is disabled,
or if the matched-star residuals fail sanity checks, the output remains
global-projection-only and schema-valid with explicit diagnostics.

## Goals

- Map real matched stars into render-image pixel coordinates when RAW and render
  image geometry are known to correspond.
- Populate `stars.detected`, `stars.catalog`, and `stars.matches`.
- Populate `diagnostics.residual_vectors`.
- Compute `quality.rms_before_tps_px` and `quality.max_residual_px`.
- Prepare reliable TPS control points for later correction.
- Keep default tests independent of real RAW files, tetra3 runtime data, and rawpy.

## Non-Goals

- Do not make real-sample TPS application a completion requirement.
- Do not change annotation schema v0.1 required fields.
- Do not change constellation line sampling semantics beyond optional use of
  already-supported TPS endpoint correction when it is valid.
- Do not add renderer or GPUI changes.
- Do not infer missing catalog coordinates or invent RA/Dec values.
- Do not treat solver crop, RAW sensor, preview, and render-image coordinates as
  interchangeable.

## Existing Context

The current solver runs tetra3 on a centered square crop from the RAW green channel:

```text
solve_crop_origin_y = (raw_height_px - solve_size) // 2
solve_crop_origin_x = (raw_width_px - solve_size) // 2
solve_crop_width = solve_size
solve_crop_height = solve_size
```

M6 established a usable CLI workflow and render output path. Current real smoke
annotations contain `plate_solution.matched_star_count`, but `stars.detected`,
`stars.catalog`, `stars.matches`, and `diagnostics.residual_vectors` are empty
because matched tetra3 centroids are solve-crop coordinates, not render-image
coordinates.

## Coordinate Mapping

M7 will introduce a small pure helper for mapping solver-crop centroids into
render-image pixels. The input is a centroid in solver-image coordinates, the crop
origin in RAW coordinates, the solve crop dimensions, the RAW dimensions, and the
render image dimensions.

The mapping is valid only when RAW and render-image geometry correspond. The M7
default sample has RAW and render dimensions `6000 x 4000`, so scale is `1.0`.
The helper should support explicit scale factors for tests and future robustness:

```text
scale_x = render_width_px / raw_width_px
scale_y = render_height_px / raw_height_px
render_x = (solve_crop_origin_x + centroid_x) * scale_x
render_y = (solve_crop_origin_y + centroid_y) * scale_y
```

If either scale cannot be derived from positive dimensions, or if the geometry
assumption is not `raw_and_render_image_same_geometry`, matched stars may be
reported for diagnostics only if their coordinate frame is unambiguous. They must
not be used as TPS controls.

M7 must record the mapping parameters in `diagnostics.solver_messages`:

```text
star_matching: solver_input_size_px width=1000 height=1000
star_matching: solve_crop_origin_px x=2500 y=1500
star_matching: solve_crop_size_px width=1000 height=1000
star_matching: render_image_size_px width=6000 height=4000
star_matching: raw_image_size_px width=6000 height=4000
star_matching: render_scale x=1.0 y=1.0
```

## Centroid Coordinate Order

M7 must not unconditionally assume tetra3 `matched_centroids` are `(row, col)` or
`(x, y)`. It must evaluate plausible coordinate orders by residual sanity and
record the selected interpretation as an implementation decision, not as an
absolute claim about tetra3's API.

The two candidate interpretations are:

- `xy`: `centroid_x = values[0]`, `centroid_y = values[1]`
- `yx`: `centroid_x = values[1]`, `centroid_y = values[0]`

For each candidate, M7 maps detected centroids to render-image pixels, projects the
matched catalog stars through the global projection model, and computes residual
lengths. The selected order is the candidate with the lower median residual only
when it passes the residual sanity gate. Diagnostics must record the selected or
rejected order:

```text
star_matching: centroid_order=xy
star_matching: residual_sanity status=passed median_px=... rms_px=... max_px=...
```

If the candidates are ambiguous or both fail the sanity gate, M7 may still emit
diagnostic residual data for the best candidate, but it must mark the residual
sanity as failed and must not provide usable TPS control points:

```text
star_matching: centroid_order=ambiguous
star_matching: residual_sanity status=failed median_px=... rms_px=... max_px=... reason=...
tps: skipped reason=star_match_residual_sanity_failed
```

## Catalog Coordinates

M7 should use a stable tetra3 interface or data returned by the solve result to map
`matched_catID` values to catalog RA/Dec. If the only available source is tetra3
package catalog tables such as `star_catalog_IDs` and `star_table`, the
implementation must isolate that access behind a small adapter and document it as
a tetra3 compatibility risk.

The adapter must record its source and tetra3 version in diagnostics when possible:

```text
star_matching: catalog_adapter source=tetra3.star_catalog_IDs+star_table tetra3_version=...
```

If the version cannot be discovered, record `tetra3_version=unknown`.

If RA/Dec cannot be reliably loaded for a matched catalog ID, that match is skipped
for `stars.catalog`, `stars.matches`, residual vectors, and TPS controls. The skip
must be counted and recorded:

```text
star_matching: skipped_catalog_coordinate count=...
```

The solver must not invent RA/Dec, reuse constellation-line coordinates, or write a
catalog star without known coordinates.

## Residual Definition

Residuals are always defined in render-image top-left pixel coordinates:

```text
residual = detected_render_position_px - projected_catalog_position_px
```

For a matched star:

- `stars.detected[].position_px` is the mapped render-image centroid.
- `stars.catalog[].projected_position_px` is the global-projected catalog position.
- `stars.matches[].residual_px.dx = detected_x - projected_x`
- `stars.matches[].residual_px.dy = detected_y - projected_y`
- `diagnostics.residual_vectors[].from_px = projected_catalog_position_px`
- `diagnostics.residual_vectors[].to_px = detected_render_position_px`

`quality.rms_before_tps_px` is the root-mean-square residual vector length across
mapped matches that have both detected and projected catalog coordinates.
`quality.max_residual_px` is the maximum residual vector length across the same
set.

## Residual Sanity Gate

M7 needs a conservative sanity gate before any point becomes usable for TPS. The
initial thresholds are M7 heuristics and should be recorded in code constants:

```text
MAX_MEDIAN_RESIDUAL_PX = 250.0
MAX_RMS_RESIDUAL_PX = 400.0
MAX_AMBIGUOUS_MEDIAN_RATIO = 1.2
```

The gate passes only when:

- at least six mapped residual vectors exist;
- median residual is finite and below `MAX_MEDIAN_RESIDUAL_PX`;
- RMS residual is finite and below `MAX_RMS_RESIDUAL_PX`;
- if both centroid-order candidates pass, the better median residual is at least
  `MAX_AMBIGUOUS_MEDIAN_RATIO` times better than the other candidate, expressed as:

```text
worse_median_px / better_median_px >= MAX_AMBIGUOUS_MEDIAN_RATIO
```

If `better_median_px` is zero, the implementation must treat the ordering as
unambiguous only when the other candidate has a positive finite median residual.

If the gate fails, M7 still writes residual diagnostics for inspection when a best
candidate can be selected, but no TPS controls are marked usable. The diagnostics
must separate counts:

```text
star_matching: matched_solver_count=147 mapped_render_count=147 residual_vectors=147
tps: control_points total=147 usable=0 rejected_sanity=147 rejected_outlier=0
```

If the gate passes, all finite residual vectors are eligible as initial TPS control
points. M4 outlier rejection may later reduce the usable set:

```text
tps: control_points total=147 usable=132 rejected_outlier=15
```

## Annotation Output

M7 writes existing schema v0.1 fields only:

- `stars.detected`
- `stars.catalog`
- `stars.matches`
- `diagnostics.residual_vectors`
- `diagnostics.solver_messages`
- `quality.rms_before_tps_px`
- `quality.rms_after_tps_px`
- `quality.max_residual_px`
- `projection.residual_correction`

No new required fields are added. Extra debug details should remain in
`diagnostics.solver_messages`. `diagnostics.tps_control_points` may be written only
because the current Rust `AnnotationDocument` type explicitly supports that
optional field. M7 must not rely on unknown JSON fields for control-point data. A
richer control-point schema is deferred to annotation schema v0.2.

## TPS Behavior

M7 prepares TPS controls but does not require TPS to be applied for the real smoke
sample.

When `--enable-tps` is not set:

```text
tps: disabled
```

When `--enable-tps` is set but star-match sanity fails:

```text
tps: skipped reason=star_match_residual_sanity_failed
```

When `--enable-tps` is set and sanity passes but there are too few usable points
after filtering:

```text
tps: skipped reason=insufficient_control_points total=... usable=...
```

When `--enable-tps` is set and fitting succeeds, M4's existing TPS endpoint-warp
path may be used. This is allowed but not required for M7 completion. If TPS is
applied, `quality.rms_after_tps_px` and `projection.residual_correction.enabled`
must accurately reflect that state.

## Testing

Default tests must be pure unit tests and must not depend on real RAW files,
tetra3 runtime data, rawpy, or SciPy unless a test is explicitly marked optional.

Required unit coverage:

- solve-crop centroid to render-pixel mapping at scale `1.0`;
- optional non-`1.0` scale mapping;
- residual vector, RMS, and max residual calculation;
- centroid-order selection by residual sanity;
- coordinate order ambiguity handling;
- missing catalog data skip diagnostics;
- residual sanity failure disables TPS control points;
- generated annotation shape still matches schema v0.1 expectations.

The ideal real smoke completion criteria are:

- `stars.detected` is not empty;
- `stars.catalog` is not empty;
- `stars.matches` is not empty;
- `diagnostics.residual_vectors` is not empty;
- diagnostics record centroid order, crop origin, mapping scale, and mapped counts;
- if TPS is not applied, diagnostics clearly state why.

If the catalog adapter fails, the solver must still write a schema-valid
annotation and record `star_matching: skipped_catalog_coordinate count=...`.
However, that state is a blocking follow-up and does not count as complete M7
residual-path success.

## Implementation Notes

Suggested Python boundaries:

- `python/solver_pipeline/star_matching.py`: pure mapping, residual, sanity, and
  annotation conversion helpers.
- `python/solver_pipeline/pipeline.py`: tetra3 adapter integration and wiring into
  `SolverResult`.
- `python/solver_pipeline/annotations.py`: extend `SolverResult` with generated
  stars, matches, residual vectors, and optional TPS control points without changing
  schema keys.

The tetra3 catalog lookup should be a small adapter function so its compatibility
risk is isolated. If the adapter cannot load coordinates, the solver must still
produce a schema-valid annotation with explicit skip diagnostics.

## Open Risks

- tetra3's `matched_centroids` coordinate order and catalog table layout may vary
  by version. M7 mitigates this with residual sanity and isolated adapters.
- The current global projection still preserves legacy offsets. Large residuals may
  reveal projection calibration issues rather than centroid mapping failures.
- If the render image ever differs from RAW geometry, M7 must refuse TPS controls
  until a real transform pipeline exists.
