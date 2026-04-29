# M4 TPS Residual Correction Design

Date: 2026-04-29

## Context

M2 introduced a JSON-only solver path and M3 made constellation line sampling
deterministic in render-image pixel space. The remaining projection error should be
handled as a residual correction layer after the global projection model, not as a
replacement for the global PTGui-style projection.

M4 adds a first TPS residual-correction path to the Python solver pipeline. It should
be small, inspectable, optional, and easy to disable. M4 must not pull rendering back
into Python and must not change the `annotation.json` v0.1 required structure.

## Design Goal

Add optional thin-plate spline residual correction over matched control stars and
apply it before M3 vector shortening. The solver should report residual metrics before
and after TPS, record which control points were used, and keep enough diagnostics to
explain why TPS was skipped or degraded.

M4 success is not "perfect alignment". Success is a stable, testable correction layer
whose inputs, outputs, skip reasons, and residual metrics are visible in
`annotation.json`.

## Approach Options

### Recommended: Optional TPS Layer With Conservative Control Filtering

Use the existing global projection as the base transform. For every matched star that
can be represented in render-image pixel coordinates, compute:

- predicted pixel from the global projection;
- observed render-image pixel coordinate;
- residual vector `observed - predicted`.

Reject obvious outliers with a simple deterministic residual cutoff, fit separate TPS
surfaces for `dx` and `dy`, then apply the fitted residual warp to global-projected
constellation endpoints before final vector shortening.

This is the recommended M4 path because it keeps projection, residual correction, and
final line shortening separated while producing a useful vertical slice.

### Alternative: Store TPS Metrics Only

Compute residuals and metrics but do not apply TPS to constellation lines yet.

This lowers implementation risk, but it does not produce a visible correction layer
and pushes the core integration problem to a later milestone.

### Alternative: Full Calibration Refactor Before TPS

Normalize all solver and render coordinate spaces first, then add TPS.

This is architecturally cleaner long term, but too large for M4 and likely to delay
the renderer path. M4 should instead expose coordinate gaps through diagnostics and
only fit TPS when render-image coordinates are clearly available.

## Scope

M4 includes:

- Adding a Python TPS residual-correction helper module.
- Keeping the global projection model as the base transform.
- Fitting TPS only from matched control points with clear render-image pixel
  coordinates.
- Computing residual metrics before and after TPS for the control set.
- Deterministic outlier rejection before fitting TPS.
- Applying TPS to global-projected constellation endpoints before M3 vector
  shortening when TPS is enabled and fit successfully.
- Recording TPS decisions and metrics in existing diagnostics/debug fields.
- Adding focused unit tests that do not require real RAW files, `rawpy`, or `tetra3`.
- Keeping CLI smoke behavior stable when TPS is not enabled.

M4 excludes:

- Changing `annotation.json` v0.1 required fields.
- Replacing the global projection model.
- Reworking tetra3 solving, distortion configuration, or database selection.
- Solving the installed tetra3 tuple-distortion warning.
- Mapping ambiguous crop/solver coordinates into render-image coordinates by guess.
- Building renderer or GPUI features.
- Adding PyO3 or Rust acceleration.

## Schema Compatibility

M4 must not add required schema fields. Existing required fields remain unchanged.

TPS information should be emitted through fields that already exist or are optional in
the M1 schema:

- `quality.rms_before_tps_px` records the global-projection residual metric when
  available.
- `quality.rms_after_tps_px` records the residual metric after TPS when TPS is fitted.
- `quality.max_residual_px` records the maximum residual considered by the M4 quality
  calculation.
- `diagnostics.solver_messages` records stable, machine-readable TPS decisions.
- `diagnostics.tps_control_points` may record optional control-point debug entries;
  the M1 Rust type already defines this field as `Option<Vec<Value>>`.
- Existing residual vector diagnostics may include before/after information only if
  it fits the existing schema.

Do not introduce undefined quality or diagnostics fields. If the current schema cannot
represent a useful TPS detail without becoming vague, prefer
`diagnostics.solver_messages` for M4 and defer richer schema evolution to a future
annotation version.

## Coordinate Rules

TPS input coordinates are render-image pixel coordinates:

- top-left origin;
- positive `x` right;
- positive `y` down;
- floating-point pixels.

Control points must have both:

- global-projection predicted render pixel coordinate;
- observed render-image pixel coordinate.

If observed coordinates are solver crop coordinates, detector preview coordinates, RAW
sensor coordinates, or otherwise ambiguous, M4 must not fit TPS from them. Record a
diagnostic instead.

Recommended diagnostic:

```text
tps: skipped reason=no_render_coordinate_control_points
```

## Control Point Filtering

M4 uses deterministic filtering only.

Suggested minimum rules:

- require at least `min_control_points` usable control points before fitting;
- hard minimum `min_control_points = 6`;
- default `min_control_points = 12` to reduce early overfitting risk;
- reject non-finite predicted, observed, or residual values;
- compute residual length in pixels;
- reject points above a configured residual cutoff;
- default cutoff can be conservative, for example `max_control_residual_px = 150.0`.

The `150.0` pixel cutoff is an M4 temporary heuristic. A later calibration milestone
should consider an image-diagonal-relative threshold once real residual distributions
are better understood.

Stable diagnostics should report counts:

```text
tps: control_points total=42 usable=38 rejected_non_finite=0 rejected_outlier=4
```

This is intentionally simpler than RANSAC. RANSAC or robust weighting can be a later
calibration milestone after M4 proves the data path.

## TPS Fitting

Fit two independent thin-plate spline surfaces:

- `dx = observed_x - predicted_x`
- `dy = observed_y - predicted_y`

The fit function takes predicted/global pixel positions as control input and residual
vectors as targets. Applying TPS to a point means:

```text
corrected_x = x + tps_dx(x, y)
corrected_y = y + tps_dy(x, y)
```

M4 may use SciPy if available in the solver environment. Imports must be lazy:

- if TPS is not enabled, do not import SciPy;
- if TPS is enabled and SciPy is unavailable, write global-only schema-valid
  annotation JSON and record a clear skip reason;
- never silently claim TPS was applied when it was not.

Required skip diagnostic:

```text
tps: skipped reason=scipy_unavailable
```

## CLI Behavior

TPS should be explicit in M4.

Add a CLI flag such as:

```bash
--enable-tps
```

Default behavior should remain the M3 global-projection-only output. This keeps the
current smoke path stable and avoids changing user-visible behavior before calibration
quality is understood.

Optional tuning flags may be added only if they are used by tests and diagnostics:

```bash
--tps-min-control-points 12
--tps-max-control-residual-px 150
```

If the user enables TPS and there are not enough usable control points, the solver
should still write schema-valid global-only annotation JSON and record:

```text
tps: skipped reason=insufficient_control_points usable=4 required=12
```

## Applying TPS To Lines

M4 applies TPS before M3 vector line shortening:

```text
global projection endpoints
  -> optional TPS warp endpoints
  -> M3 vector line shortening in final render-image px
  -> constellations.lines[].points_px
```

This keeps the final star break gap stable in corrected render-image pixel space.
Line shortening remains pure and receives final render-image pixel endpoints. M4
should not introduce dense constellation line sampling. Each emitted line remains a
two-point line.

If TPS evaluation returns a non-finite corrected endpoint, skip that line and record:

```text
tps: skipped_line line_index=12 reason=non_finite_corrected_point
```

Do not emit a constellation line with fewer than two points.

## Completion Levels

M4 has two distinct completion levels:

- **TPS path and diagnostics complete:** synthetic tests prove the TPS helper,
  filtering, diagnostics, and line application behavior, and real smoke output is
  schema-valid but may record `tps: skipped reason=no_render_coordinate_control_points`.
- **Real sample TPS correction complete:** the manual smoke sample provides usable
  render-coordinate control points, fits TPS, records before/after residual metrics,
  and applies the correction to constellation endpoints before shortening.

If the real smoke sample can only skip because render-coordinate control points are
unavailable, the implementation must not claim that real TPS correction is complete.

## Diagnostics

Use stable prefixes:

- `tps: disabled`
- `tps: skipped reason=...`
- `tps: control_points total=... usable=... rejected_non_finite=... rejected_outlier=...`
- `tps: fitted control_points=... rms_before_px=... rms_after_px=...`
- `tps: skipped_line line_index=... reason=...`

Diagnostics are not UI text. They should be stable enough for tests and later log
analysis.

## Testing

Default tests must not depend on real RAW files, `rawpy`, or `tetra3`.

Unit tests should cover:

- filtering rejects non-finite control points;
- filtering rejects residual outliers deterministically;
- insufficient usable control points skips TPS with a stable reason;
- a simple synthetic residual field reduces RMS after TPS;
- TPS correction keeps two-point lines as two-point lines;
- non-finite corrected line points are skipped rather than emitted;
- TPS-disabled path preserves M3 output behavior.

Recommended verification commands:

```bash
PYTHONPATH=python python -m pytest python
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Optional manual smoke can use the existing sample:

```bash
PYTHONPATH=python py312/bin/python -m solver_pipeline solve \
  example/022A7236.CR3 \
  example/022A7236.jpg \
  --focal-length-mm 20.5 \
  --k 1 \
  --enable-tps \
  --output /tmp/constellation-lines-annotation-m4-tps.json
```

Smoke output should record whether TPS was fitted or skipped and should remain
schema-valid in both cases.

## Open Risk

The current matched-star data path may not yet expose observed render-image pixel
coordinates. If that is true, M4 implementation should first add explicit coordinate
classification and diagnostics, then skip TPS rather than guessing.

This is an acceptable M4 outcome only if tests prove the TPS helper works on synthetic
render-coordinate control points and the real smoke output explains why TPS was not
applied.

## Roadmap Update

After implementation:

- mark M4 TPS residual correction items complete only when TPS can either fit or skip
  with stable diagnostics;
- keep the tetra3 distortion warning as a solver calibration follow-up unless M4
  directly proves it blocks TPS input quality;
- keep renderer work in M5;
- record verification commands and smoke TPS status in `ROADMAP.md`.
