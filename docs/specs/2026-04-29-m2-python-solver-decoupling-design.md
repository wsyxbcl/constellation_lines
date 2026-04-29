# M2 Python Solver Decoupling Design

Date: 2026-04-29

## Context

M1 established `annotation.json` v0.1 as the boundary between the Python solver and
future Rust rendering tools. The current prototype still keeps solving, projection,
constellation line sampling, and final image drawing together in `utils.py`.

M2 should move the first useful vertical slice into `python/solver_pipeline`: solve a
RAW/render-image pair with the current assumptions, sample constellation lines into
render-image pixel coordinates, and write `annotation.json`. It should not draw a
final image.

## Design Goal

Create a Python solver pipeline that emits schema-compatible `annotation.json` from
the existing prototype logic while preserving current solving behavior as closely as
possible. The milestone is successful when the new CLI can produce JSON that passes
the M1 schema contract and contains real plate solution/projection metadata plus
sampled constellation polylines.

## Recommended Approach

Use a conservative adapter-first refactor:

- Add thin wrappers or small copied/adapted slices of existing `FishEyeImage` logic
  under `python/solver_pipeline`.
- Keep the old root prototype files in place during M2, but stop treating root
  `__main__.py` as the future CLI.
- Add a new CLI at `python -m solver_pipeline solve ...`.
- Reproduce current constellation line projection behavior into JSON instead of
  drawing with `ImageDraw`.

Two alternatives were considered:

- Rewrite the solver pipeline cleanly from scratch. This would create better module
  boundaries immediately, but risks changing working astronomy behavior before the
  schema/render boundary is proven.
- Patch `utils.py` to emit JSON directly. This is fastest, but it keeps drawing-era
  coupling and makes future tests harder.

The adapter-first refactor is the right M2 compromise: it produces the new artifact
without hiding old assumptions or attempting M3-level geometry cleanup.
Do not force a large-scale move of `utils.py` or `FishEyeImage` in M2.

## Scope

M2 includes:

- New solver pipeline modules under `python/solver_pipeline`.
- A CLI command: `python -m solver_pipeline solve RAW_PATH RENDER_IMAGE_PATH --output annotation.json`.
- RAW loading and preprocessing equivalent to the current prototype.
- Tetra3 solving equivalent to the current prototype.
- Focal-length calculation fallback equivalent to the current prototype.
- Constellation line sampling into `constellations.lines[].points_px`.
- Schema-compatible annotation dictionary generation and JSON writing.
- Debug data for matched stars when available.
- Python tests for pure line/document assembly behavior.
- An optional integration/smoke path that can run on existing local fixtures when
  astronomy dependencies and sample files are present.

M2 excludes:

- Rendering final composite images.
- Drawing into JPEGs with PIL.
- TPS residual correction.
- Fixing vertical/near-vertical line splitting.
- Reworking the projection model beyond documenting current behavior.
- Running the Rust renderer.
- GPUI integration.
- Bundling or installing Python dependencies.

## Module Layout

Add these modules:

```text
python/solver_pipeline/
  __main__.py
  cli.py
  pipeline.py
  projection.py
  annotations.py
  data_paths.py
```

Responsibilities:

- `cli.py`: argparse command handling and exit codes.
- `__main__.py`: calls `cli.main()`.
- `pipeline.py`: orchestrates RAW loading, tetra3 solving, optional focal-length
  calculation, line sampling, and annotation writing.
- `projection.py`: pure-ish projection helpers adapted from `rot`, `x_y`,
  `lens_func`, and `rot_shift`.
- `annotations.py`: converts pipeline results into the M1 annotation dictionary.
- `data_paths.py`: resolves bundled data paths such as `data/conslines.npy`.

Existing `python/solver_pipeline/annotation.py` remains the small M1 fixture helper.
M2 may reuse its `SCHEMA_VERSION` and JSON writer, but real solver annotation assembly
should live in `annotations.py` to keep fixture helpers separate from pipeline output.

Functions copied or adapted into `projection.py` from legacy `utils.py` must include
short source comments. The comments should explicitly state that M2 preserves the
legacy angle conventions, sign conventions, coordinate assumptions, and `-16` pixel
shift so M3 can review them deliberately.

## CLI Contract

Primary command:

```bash
PYTHONPATH=python python -m solver_pipeline solve RAW_PATH RENDER_IMAGE_PATH --output annotation.json
```

Options:

- `--focal-length-mm FLOAT`: optional known focal length. If omitted, the pipeline
  may compute it from matched stars using current prototype behavior. Supplying this
  option is the recommended smoke-test path.
- `--k FLOAT`: PTGui fisheye `k` value, default `1.0`. This is the M2 CLI default
  chosen to match the current prototype invocation pattern; it is not a universal
  calibration value for every lens.
- `--solve-size INT`: centered square solve crop size, default `1000`.
- `--sensor {full_frame,apsc}`: pixel-size heuristic, default `full_frame`.
- `--pixel-size-mm FLOAT`: override pixel size.
- `--raw-iso-corr`: retain the current optional ISO correction behavior.
- `--constellation-lines PATH`: override bundled `data/conslines.npy` for tests.

The command writes JSON only. It must not create a composite image or mutate source
files.

Pixel size precedence:

1. `--pixel-size-mm` when supplied.
2. `--sensor` heuristic: `full_frame` uses `24 / raw_height_px`; `apsc` uses
   `24 / raw_height_px / 1.55`.
3. Legacy fallback behavior only if neither explicit option nor known sensor heuristic
   can be applied.

M2 does not use EXIF lens databases or camera databases for pixel size.

## Data Flow

1. CLI parses input paths and solver options.
2. Pipeline opens the render image to record `image.width_px` and `image.height_px`.
3. Pipeline loads the RAW via `rawpy`, extracts the green channel as the current
   prototype does, and records RAW dimensions.
4. Pipeline runs `tetra3.solve_from_image` on the centered solve crop with the same
   distortion argument currently used.
5. Pipeline stores plate solution fields in degrees:
   - `center_ra_deg` from tetra3 `RA`;
   - `center_dec_deg` from tetra3 `Dec`;
   - `roll_deg` from tetra3 `Roll`.
6. If no focal length is supplied, pipeline calculates focal length from the first
   two matched stars using current prototype behavior. If this is impossible, the
   CLI must fail with a clear error instead of writing a guessed value.
7. Pipeline samples constellation lines using the current projection and break-gap
   logic, but returns point arrays instead of drawing them.
8. Pipeline assembles `annotation.json` with M1 fields and writes pretty JSON.

## Current Behavior To Preserve

M2 should preserve these prototype decisions:

- RAW processing uses `rawpy.postprocess(gamma=(1, 1), no_auto_bright=True, output_bps=16)`.
- Solver input is a centered square crop of the RAW green channel.
- Tetra3 is called with `distortion=[-0.5, 0]` and `return_matches=True`.
- `f`, `k`, and `pixel_size` feed the PTGui fisheye projection.
- Constellation source data comes from `data/conslines.npy` unless overridden.
- Line visibility keeps the existing angular-separation threshold:
  `angular_separation < 0.4 * pi` for either endpoint.
- The current `-16` pixel shift is preserved and explicitly documented in code as
  legacy behavior to revisit in M3.
- Default `k=1.0` is a CLI/prototype default, not a calibrated lens recommendation.

## Known Geometry Limitations

M2 deliberately preserves these limitations so the output stays comparable to the
prototype:

- Slope-based line shortening can divide by zero for vertical segments.
- Projection and line sampling are not yet projection-safe for every sky segment.
- No clipping is performed by the solver.
- No TPS residual correction is applied.
- The render image and RAW are assumed to share identical geometry.

M3 is responsible for normalizing angle units, replacing slope-based splitting,
documenting projection-safe line sampling, and improving deterministic geometry.

M2 must still isolate these failures per line. A vertical or near-vertical line
sampling error should skip that line and append a warning to
`diagnostics.solver_messages`; it should not crash the entire CLI.

## Annotation Mapping

Required top-level fields:

- `schema_version`: `SCHEMA_VERSION`.
- `metadata.created_by`: `solver_pipeline`.
- `image`: render image dimensions and `render_image_top_left_px`.
- `source_geometry`: RAW/render paths, same-geometry assumption, forbidden operations,
  and RAW dimensions when available.
- `plate_solution`: tetra3 RA/Dec/Roll and solver name.
- `projection`: `ptgui_fisheye` with typed `focal_length_mm`, `k`, `pixel_size_mm`,
  and image center.
- `quality`: `unknown` for M2 unless enough residual metrics are available.
- `stars`: detected/catalog/matches arrays built from tetra3 match data when present.
- `constellations.lines`: sampled render-image pixel polylines.
- `diagnostics.residual_vectors`: may be empty if match data is insufficient.

Optional fields:

- `mask`: omitted in M2.
- `style`: omitted in M2.

Path fields remain metadata only. The solver should not require them to exist beyond
the paths it actually opens as inputs.

Any sampled constellation line with fewer than two usable points must be skipped and
reported in `diagnostics.solver_messages`. The pipeline must not emit a line that
would fail `AnnotationDocument::validate_basic()`.

## Star And Diagnostic Data

Tetra3 match data is implementation-dependent, so M2 should handle missing match
keys gracefully.

When `matched_centroids` and `matched_catID` are available and their coordinates can
be mapped unambiguously to render-image pixels:

- create detected star entries with IDs such as `detected-0`;
- create catalog star entries with IDs such as `tetra3-<cat_id>`;
- create match entries with `used_for_fit: true`;

If coordinate mapping for matches is ambiguous in M2, keep `stars.detected`,
`stars.catalog`, and `stars.matches` as empty arrays plus
`diagnostics.solver_messages` explaining what was omitted. Do not invent precise
render-image coordinates, and do not put centered solve-crop coordinates into
render-image pixel fields.

## Error Handling

CLI failures should return non-zero and print a concise error:

- missing input file;
- RAW loading failure;
- render image loading failure;
- tetra3 solve failure or missing required `RA`, `Dec`, or `Roll`;
- focal-length calculation requested by omission but impossible due to insufficient
  match data;
- JSON write failure.

The pipeline must not leave partial output silently. If writing fails, the exception
should surface through the CLI as a failure.
JSON output should be written to a temporary file in the destination directory and
then atomically replaced into the requested output path. This avoids leaving a
half-written `annotation.json` if serialization or writing fails.

Heavy astronomy/image dependencies such as `rawpy`, `tetra3`, and `PIL` should be
imported lazily inside the real solve path where practical. Default unit tests must
not require these packages or real RAW files.

## Testing Strategy

Use test seams around expensive astronomy dependencies:

- Unit-test annotation assembly from a fake pipeline result.
- Unit-test line sampling with small synthetic constellation arrays where possible.
- Unit-test CLI argument parsing without invoking `rawpy` or `tetra3`.
- Keep a smoke/integration test optional or marked so it only runs when dependencies
  and sample files are present.

Default pytest must not depend on real RAW files, `tetra3`, or `rawpy`. Real-image
solving remains a manual smoke command or an explicitly marked optional integration
test.

Recommended test commands:

```bash
PYTHONPATH=python python -m pytest python
cargo test --workspace
```

For the real fixture smoke run, use an explicit command outside normal tests:

```bash
PYTHONPATH=python python -m solver_pipeline solve \
  example/022A7236.CR3 \
  example/022A7236.jpg \
  --focal-length-mm 20.5 \
  --k 1 \
  --output /tmp/constellation-lines-annotation.json
```

Then verify the output parses with the Rust schema when practical.

## Roadmap Update

After M2 implementation, mark solver decoupling and JSON output items complete only
when:

- the CLI writes `annotation.json`;
- Python no longer draws the final composite in the new pipeline path;
- generated JSON matches the M1 schema;
- current projection limitations are documented for M3;
- verification commands and outcomes are recorded in `ROADMAP.md`.
