# M1 Annotation Schema Design

Date: 2026-04-29

## Context

M0 created the Rust workspace, Python package stub, fixture directory, and repository
documentation. The next milestone is a stable `annotation.json` v0.1 boundary between
the Python solving pipeline and Rust rendering/editing tools.

The existing Python prototype currently mixes solving, projection, and drawing in
`utils.py`. M1 should define the data contract before M2 moves solver behavior into
`python/solver_pipeline`. M1 should not change solving behavior or render images.

## Design Goal

Define a versioned, human-inspectable `annotation.json` v0.1 schema that can be
read and written by Rust and emitted by Python. The schema must make coordinate
spaces, units, geometry assumptions, calibration quality, and renderer inputs
explicit enough that later solver and renderer work can proceed independently.

## Recommended Approach

Use a strongly typed Rust serde schema as the source of truth, backed by a minimal
fixture JSON file and a Python helper that emits the same shape.

Two alternatives were considered:

- JSON Schema as source of truth: useful for external validation, but adds a second
  schema language before the Rust renderer exists.
- Python dataclasses as source of truth: convenient for the current solver, but makes
  the Rust renderer consume a Python-owned contract.

Rust serde types are the best v0.1 source of truth because the immediate renderer
consumer is Rust, and serde roundtrip tests can protect field names and required
structure early. A JSON Schema file can be generated or hand-written later if external
tooling needs it.

Serde should parse the document structure, while a lightweight
`AnnotationDocument::validate_basic()` method checks only structural constraints that
serde cannot express. M1 should not perform business validation such as RA/Dec ranges,
path existence, magnitude ranges, or RFC 3339 timestamp parsing.

## Scope

M1 includes:

- Rust data types in `crates/annotation_schema`.
- A committed minimal fixture at `examples/fixtures/minimal_annotation.json`.
- Rust parse and roundtrip tests for the fixture.
- A Python-side helper that builds or validates fixture-level annotation dictionaries.
- Documentation of required fields, optional fields, units, and coordinate conventions.

M1 excludes:

- Moving the existing solver out of `utils.py`.
- Producing real annotations from RAW/JPEG inputs.
- Rendering constellation lines.
- TPS fitting implementation.
- GPUI integration.
- Full JSON Schema generation.

## Top-Level Shape

The top-level JSON object should contain these required fields:

```json
{
  "schema_version": "0.1.0",
  "metadata": {},
  "image": {},
  "source_geometry": {},
  "plate_solution": {},
  "projection": {},
  "quality": {},
  "stars": {},
  "constellations": {},
  "diagnostics": {}
}
```

Optional top-level fields:

```json
{
  "mask": {},
  "style": {}
}
```

`mask` and `style` are metadata hooks only. The solver must not require them to
produce valid annotations. An annotation without `mask` and `style` is valid when all
required fields and basic validation constraints pass.

Rust and Python should both define a schema version constant:

- Rust: `pub const SCHEMA_VERSION: &str = "0.1.0";`
- Python: `SCHEMA_VERSION = "0.1.0"`

Tests should reference these constants rather than duplicating the literal where the
language makes that practical.

## Coordinate And Unit Rules

All render-image coordinates use pixel units with:

- origin at the top-left image corner;
- positive `x` to the right;
- positive `y` downward;
- floating-point values allowed;
- coordinates measured in the render image, not RAW sensor space.

Spherical coordinates use:

- right ascension in degrees in schema fields named `ra_deg`;
- declination in degrees in schema fields named `dec_deg`;
- angles in radians only when the field name ends in `_rad`.

This deliberately favors human-inspectable schema fields over internal solver units.
Python and Rust internals may use radians, but schema field names must disclose units.

## Field Groups

### `metadata`

Records provenance without affecting rendering.

Required fields:

- `created_by`: string, such as `solver_pipeline`.
- `created_at`: nullable string. The fixture may use `null`.

Optional fields:

- `notes`: string.

M1 intentionally does not introduce `chrono` or validate timestamp format.

### `image`

Describes the render target geometry.

Required fields:

- `width_px`: integer greater than zero.
- `height_px`: integer greater than zero.
- `coordinate_frame`: fixed string `render_image_top_left_px`.

Optional fields:

- `render_image_path`: string path or URI for diagnostics only.

### `source_geometry`

Records the RAW/render-image relationship.

Required fields:

- `raw_path`: nullable string.
- `render_image_path`: nullable string.
- `assumption`: fixed string `raw_and_render_image_same_geometry` for v0.1.
- `operations_forbidden`: array of strings including `crop`, `resize`, `rotate`,
  `perspective_correction`, and `lens_correction`.

Optional fields:

- `raw_width_px`: integer.
- `raw_height_px`: integer.

All path fields are metadata in M1. Validation must not check whether paths exist.

### `plate_solution`

Stores the base sky solution from the Python solver.

Required fields:

- `center_ra_deg`: float.
- `center_dec_deg`: float.
- `roll_deg`: float.
- `solver`: string.

Optional fields:

- `field_of_view_deg`: float.
- `matched_star_count`: integer.

### `projection`

Describes how sky coordinates were projected into render-image coordinates.

Required fields:

- `model`: string. For the first fixture, use `ptgui_fisheye`.
- `parameters`: typed object for `ptgui_fisheye` with `focal_length_mm`, `k`, and
  `pixel_size_mm` numeric fields.
- `center_px`: object with `x` and `y` floats.

Optional fields:

- `residual_correction`: object describing whether TPS is disabled or enabled.

For v0.1, TPS may be represented as disabled:

```json
{
  "enabled": false,
  "model": "none"
}
```

`projection.parameters` must not be implemented as an untyped
`HashMap<String, f64>` in M1. Define an explicit `PtguiFisheyeParameters` Rust type
with:

- `focal_length_mm`: float.
- `k`: float.
- `pixel_size_mm`: float.

When another projection model is needed, evolve `projection` into a tagged enum
rather than weakening v0.1 into a generic numeric map.

### `quality`

Summarizes calibration quality.

Required fields:

- `status`: string, one of `unknown`, `ok`, `warning`, or `failed`.

Optional fields:

- `rms_before_tps_px`: float.
- `rms_after_tps_px`: float.
- `max_residual_px`: float.
- `warnings`: array of strings.

### `stars`

Contains detected stars, catalog stars, and match data. Empty arrays are valid in
the minimal fixture.

Required fields:

- `detected`: array.
- `catalog`: array.
- `matches`: array.

Detected star fields:

- `id`: string.
- `position_px`: point object with `x` and `y`.
- `brightness`: optional float.

Catalog star fields:

- `id`: string.
- `catalog`: string.
- `ra_deg`: float.
- `dec_deg`: float.
- `magnitude`: optional float.
- `projected_position_px`: optional point.

Match fields:

- `detected_id`: string.
- `catalog_id`: string.
- `used_for_fit`: boolean.
- `residual_px`: optional vector with `dx` and `dy`.

### `constellations`

Contains sampled render-space polylines for the renderer.

Required fields:

- `lines`: array.

Line fields:

- `id`: string.
- `constellation`: optional string.
- `from_catalog_id`: optional string.
- `to_catalog_id`: optional string.
- `points_px`: array of at least two point objects.
- `visible`: boolean.

The solver is responsible for sampling lines into render-image pixel coordinates.
The renderer is responsible for clipping or masking them.

`AnnotationDocument::validate_basic()` must reject any constellation line with fewer
than two `points_px` entries.

### `diagnostics`

Keeps debug data inspectable without making it central to rendering.

Required fields:

- `residual_vectors`: array.

`residual_vectors` must allow an empty array. Diagnostics are required so the
debugging contract is always present, but individual diagnostics may be absent when
the solver has not produced them yet.

Residual vector fields:

- `catalog_id`: string.
- `from_px`: point.
- `to_px`: point.
- `used_for_fit`: boolean.

Optional fields:

- `solver_messages`: array of strings.
- `tps_control_points`: array.

### `mask`

Optional metadata for a separate mask artifact.

Fields:

- `path`: string.
- `semantics`: fixed string `white_shows_overlay_black_hides_overlay`.
- `feather_radius_px`: float.
- `invert`: boolean.

The mask image is not embedded in `annotation.json`.
The path is metadata and is not checked for existence in M1.

### `style`

Optional renderer style defaults.

Fields:

- `path`: string for a separate style file.
- `inline`: arbitrary JSON object represented as `serde_json::Value` in Rust.

Style must remain optional because solving should not depend on rendering choices.
M1 should not define a complete renderer style schema. The style path is metadata
and is not checked for existence in M1.

## Rust Types

`crates/annotation_schema` should expose:

- `SCHEMA_VERSION`
- `AnnotationDocument`
- `Metadata`
- `ImageInfo`
- `SourceGeometry`
- `PlateSolution`
- `Projection`
- `PtguiFisheyeParameters`
- `Quality`
- `Stars`
- `DetectedStar`
- `CatalogStar`
- `StarMatch`
- `Constellations`
- `ConstellationLine`
- `Diagnostics`
- `MaskMetadata`
- `StyleMetadata`
- `PointPx`
- `VectorPx`

Enums should be used when the allowed value set is small and meaningful:

- `CoordinateFrame`
- `GeometryAssumption`
- `QualityStatus`
- `MaskSemantics`

The serde representation should use `snake_case` field names matching the JSON.
Do not use `deny_unknown_fields` globally. Unknown enum variants should fail, but
extra fields on ordinary objects should be tolerated during M1 so the schema can
evolve without breaking older tooling unnecessarily.

`AnnotationDocument::validate_basic()` should return `Result<(), AnnotationError>` or
an equivalent lightweight error type. It should check only:

- `schema_version == SCHEMA_VERSION`;
- `image.width_px > 0`;
- `image.height_px > 0`;
- every constellation line has at least two points.

It should not check:

- RA/Dec ranges;
- path existence;
- star magnitude ranges;
- timestamp format;
- whether catalog IDs referenced by lines or matches exist.

## Python Helper

`python/solver_pipeline` should add a small annotation helper in M1, not a real
solver. It should be able to build the minimal fixture shape using ordinary Python
dicts. It should define `SCHEMA_VERSION = "0.1.0"` and reuse that constant in tests.

This helper exists to test the cross-language boundary early. It should not call
`rawpy`, `tetra3`, `PIL`, or the existing `FishEyeImage` implementation.

Python tests should not shell out to `cargo`. Rust tests are responsible for parsing
the committed fixture. Python tests are responsible for checking that the helper
produces the expected top-level keys and schema version.

## Fixture

The first fixture should be intentionally small:

- image dimensions: `1000 x 667`;
- same-geometry source assumption;
- one plate solution with plausible numeric values;
- projection parameters matching the current prototype concepts;
- one detected star, one catalog star, and one match;
- one constellation line with two or three render-space points;
- diagnostics with one residual vector;
- mask and style metadata present but optional in the Rust type.

The fixture should demonstrate coordinates and units, not scientific correctness.
Rust tests should also cover a second annotation value without `mask` or `style` and
assert that it remains valid.

## Error Handling

Rust parsing should fail when required fields are missing or enum values are invalid.
M1 does not need custom validation for every numeric range. `validate_basic()` should
enforce only schema version, positive image dimensions, and constellation line point
counts. Range validation and path existence checks can be added later once real solver
output exists.

## Testing And Verification

M1 implementation should verify:

```bash
cargo fmt --all -- --check
cargo test --workspace
PYTHONPATH=python python -m pytest python
```

If pytest is not configured yet, M1 should add minimal Python tests under
`python/tests/` and keep them dependency-light.

Rust tests should include:

- parse the fixture into `AnnotationDocument`;
- serialize it back to pretty JSON;
- parse the serialized JSON again;
- assert key fields such as `schema_version`, image dimensions, coordinate frame,
  mask semantics, and at least one line point.
- call `validate_basic()` on the fixture;
- parse and validate an annotation that omits `mask` and `style`;
- assert that invalid enum variants fail during serde parsing;
- assert that ordinary extra fields are tolerated;
- assert that a line with fewer than two points fails `validate_basic()`.

Python tests should include:

- build a minimal annotation dictionary;
- write it as JSON;
- assert required top-level keys and schema version;
- assert `SCHEMA_VERSION` is used by the generated dictionary.

Python tests should not call Cargo or depend on Rust test execution. Cross-language
consistency is protected by the shared committed fixture and matching schema version
constants.

## Roadmap Update

After M1 implementation, mark schema definition, fixture, Rust roundtrip tests, and
Python helper tests complete. Keep M2 as the next milestone: decoupling the current
Python solver from drawing and emitting real `annotation.json`.
