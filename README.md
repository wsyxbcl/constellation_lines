# constellation-lines

`constellation-lines` is a single-image constellation annotation tool for
wide-angle astrophotography.

The v1 workflow is built around a stable `annotation.json` boundary:

1. Python solves the image and emits astronomy/calibration data.
2. Rust reads the annotation data and renders overlays, masks, previews, and exports.
3. A later GPUI app will provide the interactive finishing workflow.

The current repository still contains the original Python prototype at the root.
The new workspace scaffold is intentionally minimal so the solver can be decoupled
in a focused M2 change.

## Repository Layout

```text
crates/
  annotation_schema/   # future serde types for annotation.json
  geometry_core/       # future pure Rust geometry kernels
  render_core/         # future headless renderer
python/
  solver_pipeline/     # future Python solving pipeline package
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

## Bootstrap Verification

```bash
cargo metadata --format-version 1
cargo fmt --all -- --check
cargo test --workspace
PYTHONPATH=python python -c "import solver_pipeline; print(solver_pipeline.__version__)"
```

Expected Python output:

```text
0.0.0-bootstrap
```
