# M3 Projection and Line Sampling Cleanup Design

Date: 2026-04-29

## Context

M2 added a JSON-only Python solver pipeline and preserved legacy constellation line
projection behavior. The smoke output now writes valid `annotation.json`, but line
sampling still uses the legacy slope-based shortening path inherited from `utils.py`.
That path is fragile for vertical, near-vertical, and coincident endpoints.

M3 focuses only on projection output and constellation line sampling that the project
controls directly. It does not change the solver body, RAW preprocessing, tetra3
configuration, TPS behavior, or the `annotation.json` v0.1 required structure.

## Design Goal

Replace slope-based line shortening with deterministic vector-based shortening in
render-image pixel space. The output remains `constellations.lines[].points_px`.
Invalid or too-short lines are skipped with explicit diagnostics instead of producing
schema-invalid lines or crashing the CLI.

## Scope

M3 includes:

- Naming and documenting the legacy RAW-to-render pixel shift as a constant.
- Keeping internal helper units explicit through `_rad`, `_deg`, and `_px` suffixes
  where new or cleaned-up helpers are introduced.
- Sampling constellation endpoints into render-image pixel coordinates before line
  shortening.
- Replacing slope-based endpoint shortening with vector-based endpoint shortening.
- Skipping coincident or too-short render-space lines deterministically.
- Adding diagnostics messages for skipped line reasons and active sampling settings.
- Adding unit tests for vertical, near-vertical, coincident, and deterministic output
  cases.
- Updating documentation and roadmap verification notes.

M3 excludes:

- Changing the `annotation.json` v0.1 required structure.
- Removing or recalibrating the legacy `-16` pixel shift.
- Rewriting the full projection model.
- Changing tetra3 solve parameters or resolving the installed tetra3 distortion
  warning.
- Mapping matched-star crop coordinates to render-image coordinates.
- TPS residual correction.
- Rendering images.

## Schema Compatibility

M3 must not add required fields to `annotation.json`. Required M1 schema fields remain
unchanged.

Any new debug information should use existing optional/debug channels:

- `diagnostics.solver_messages` for human-readable warnings and sampling notes.
- Existing optional metadata objects only if they already fit the schema without
  becoming required.

Do not change `AnnotationDocument::validate_basic()` requirements in M3 unless a test
proves the current validator accepts schema-invalid output.

## Coordinate And Unit Rules

Line shortening input:

- two endpoints already projected into render-image pixel coordinates;
- top-left origin;
- positive `x` right;
- positive `y` down;
- floating-point pixel values.

Line shortening output:

- either two shortened `points_px` entries;
- or no line, with a deterministic skip reason appended to diagnostics.

Python internals may still preserve legacy projection behavior, but new or cleaned-up
helpers should disclose units in names:

- `_rad` for radians;
- `_deg` for degrees;
- `_px` for pixels.

M3 should avoid broad rewrites of older projection code. Rename or add helpers only
where it reduces ambiguity in the line-sampling path.

## Legacy Shift

The M2 adapter preserves the historical `-16` pixel shift from the old drawing code.
M3 must not silently remove it.

Define a named constant in the projection module, for example:

```python
LEGACY_RAW_TO_RENDER_SHIFT_PX = -16.0
```

Use that constant anywhere the shift is applied. Add a solver diagnostic message
stating that the legacy pixel shift is active. Removing or recalibrating this shift
is deferred to a later milestone.

## Vector-Based Shortening

Replace the current slope logic:

```text
slope = (y2 - y1) / (x2 - x1)
```

with vector logic:

1. Compute `dx = x2 - x1` and `dy = y2 - y1`.
2. Compute `length = hypot(dx, dy)`.
3. If `length <= 0`, skip the line as coincident endpoints.
4. If `length <= 2 * break_gap_px`, skip the line as too short to shorten.
5. Compute the unit vector: `ux = dx / length`, `uy = dy / length`.
6. Return:
   - `p1 = (x1 + ux * break_gap_px, y1 + uy * break_gap_px)`;
   - `p2 = (x2 - ux * break_gap_px, y2 - uy * break_gap_px)`.

This handles vertical and near-vertical lines without division by zero. It also keeps
behavior deterministic for all finite input coordinates.

`break_gap_px` should remain `20.0` in M3 to preserve the old visual intent. Define it
as a named constant, for example:

```python
LEGACY_STAR_BREAK_GAP_PX = 20.0
```

## Skip Reasons

Skipped lines should be reported through `diagnostics.solver_messages`. Messages
should include the line index and a stable reason string.

Recommended reason strings:

- `coincident_endpoints`
- `too_short_after_projection`
- `non_finite_projected_point`
- `outside_visibility_threshold`
- `projection_error`

The pipeline must never emit a constellation line with fewer than two `points_px`
entries. Schema validation must continue to pass.

## Testing

Unit tests should cover:

- a vertical render-space line shortens without raising;
- a near-vertical render-space line produces finite coordinates;
- coincident render-space endpoints are skipped with reason `coincident_endpoints`;
- a very short render-space line is skipped with reason `too_short_after_projection`;
- repeated calls with the same inputs produce identical outputs;
- sampled lines always contain either exactly two points or are omitted;
- diagnostics include the legacy shift message when line sampling runs.

Existing projection smoke behavior should continue to run under default pytest without
requiring real RAW files, `rawpy`, or `tetra3`.

Recommended verification commands:

```bash
PYTHONPATH=python python -m pytest python
cargo test --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
```

Optional smoke verification can reuse:

```bash
PYTHONPATH=python py312/bin/python -m solver_pipeline solve \
  example/022A7236.CR3 \
  example/022A7236.jpg \
  --focal-length-mm 20.5 \
  --k 1 \
  --output /tmp/constellation-lines-annotation-m3.json
```

Success for M3 is not measured only by fewer skipped warnings. The primary success
criteria are deterministic output, explainable skipped-line diagnostics, vertical and
near-vertical safety, and schema-valid JSON.

## Tetra3 Distortion Warning

The installed tetra3 package warns that tuple distortion `[-0.5, 0]` is ignored.
M3 should not address this. Record it as a follow-up investigation before or during
M4/M5, where solver calibration and renderer behavior can be reviewed with clearer
separation.

## Roadmap Update

After implementation:

- mark M3 line-sampling cleanup items complete;
- keep TPS work in M4;
- keep renderer work in M5;
- add verification notes for vertical/near-vertical/coincident tests;
- record any smoke-output skip counts without making skip reduction the sole success
  criterion.
