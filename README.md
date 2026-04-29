# constellation-lines

`constellation-lines` is a single-image constellation annotation tool for
wide-angle astrophotography.

The v1 workflow is built around a stable `annotation.json` boundary:

1. Python solves the image and emits astronomy/calibration data.
2. Rust reads the annotation data and renders overlays, masks, previews, and exports.
3. A later GPUI app will provide the interactive finishing workflow.

The repository still contains the original Python prototype at the root. New
development happens through the `python/solver_pipeline` package and Rust workspace
crates.

## Repository Layout

```text
crates/
  annotation_schema/   # future serde types for annotation.json
  geometry_core/       # future pure Rust geometry kernels
  render_core/         # future headless renderer
python/
  solver_pipeline/     # Python solver pipeline and annotation JSON helpers
examples/
  fixtures/            # future small reproducible fixtures
example/               # existing sample RAW/JPEG files
data/                  # existing catalog and constellation-line data
```

## V1 Assumptions

The first version assumes the RAW and render JPEG/PNG have identical geometry. Do
not crop, resize, rotate, apply perspective correction, or apply lens correction to
the render image unless a later transform pipeline explicitly records that change.

The Python solver must not mutate source RAW or edited JPEG files. Masks and rendered
outputs are separate artifacts.

## Solver CLI

M2 adds a JSON-only solver path:

```bash
PYTHONPATH=python python -m solver_pipeline solve \
  example/022A7236.CR3 \
  example/022A7236.jpg \
  --focal-length-mm 20.5 \
  --k 1 \
  --output /tmp/constellation-lines-annotation.json
```

The CLI writes `annotation.json`; it does not draw into the JPEG or create a final
composite image.

`--focal-length-mm` is the recommended M2 smoke-test path. If it is omitted, the
pipeline does not guess a focal length when matched-star data is insufficient.

`--k` defaults to `1.0` in the M2 CLI to match the current prototype invocation
pattern. That default is not a calibrated value for every lens.

Pixel size precedence is:

1. `--pixel-size-mm`
2. `--sensor` heuristic
3. legacy fallback

M2 does not use EXIF lens databases or camera databases for pixel size.

## Bootstrap Verification

```bash
cargo metadata --format-version 1
cargo fmt --all -- --check
cargo test --workspace
PYTHONPATH=python python -m pytest python
```
