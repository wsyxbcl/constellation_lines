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

## End-to-End CLI Workflow

The current CLI vertical slice solves a RAW/render-image pair, then renders both a
finished composite PNG and a transparent overlay PNG.

```bash
PYTHONPATH=python python -m solver_pipeline solve \
  example/022A7236.CR3 \
  example/022A7236.jpg \
  --focal-length-mm 20.5 \
  --k 1 \
  --output /tmp/constellation-lines-smoke/annotation.json
```

The annotation records `image.render_image_path`, so the renderer can infer the
input image when the path still exists:

```bash
cargo run -p render_cli -- render \
  --annotation /tmp/constellation-lines-smoke/annotation.json \
  --output /tmp/constellation-lines-smoke/composite.png \
  --overlay-output /tmp/constellation-lines-smoke/overlay.png \
  --line-width-px 2.0 \
  --line-opacity 0.8
```

Pass `--image <path>` to override the image recorded in the annotation.

For the committed real sample, the recommended starting style is:

```text
line_width_px = 2.0
line_opacity = 0.8
line_rgb = white
```

For inspection, `--line-width-px 3.0 --line-opacity 0.9` can make the first render
easier to see.

The smoke script runs the same workflow and writes `annotation.json`,
`composite.png`, and `overlay.png`:

```bash
scripts/smoke_real_sample.sh
```

Override paths and style with environment variables:

```bash
RAW=example/022A7236.CR3 \
IMAGE=example/022A7236.jpg \
OUTPUT_DIR=/tmp/constellation-lines-smoke \
FOCAL_LENGTH_MM=20.5 \
LINE_WIDTH_PX=2.0 \
LINE_OPACITY=0.8 \
scripts/smoke_real_sample.sh
```

## GPUI Preview App

The native GPUI app opens an existing render image and `annotation.json` for
interactive preview, layer toggles, basic style tuning, diagnostics, and export.

```bash
cargo run -p app_gpui -- \
  --image /tmp/constellation-lines-smoke/render.jpg \
  --annotation /tmp/constellation-lines-smoke/annotation.json \
  --output-dir /tmp/constellation-lines-gpui-export
```

If `--image` is omitted, the app uses `annotation.image.render_image_path` with
the same path rules as `render_cli`. If `--output-dir` is omitted, exports are
written beside the annotation.

The app writes deterministic output files:

```text
gpui-composite.png
gpui-overlay.png
gpui-style.json
```

Current style controls are intentionally small: line width, opacity, and white /
warm / cyan color presets. The Advanced Match Inspector is a diagnostic escape
hatch. It does not refit TPS; saving after toggling match usage disables stale TPS
metadata in the annotation.

## Geometry Constraints

The RAW and render JPEG/PNG must have identical geometry for the current workflow.
Do not crop, resize, rotate, apply perspective correction, or apply lens correction
between the RAW solve input and render image. All rendered constellation points are
stored in render-image top-left pixel coordinates.

## Common Failures

- `annotation image.render_image_path is missing; pass --image <path>`: the
  annotation does not record a render image path. Re-run with `--image`.
- `image does not exist: ...`: the explicit or inferred render image path cannot be
  found.
- `image dimensions do not match annotation: expected WxH, got WxH`: the render
  image geometry differs from the annotation.
- `invalid --line-opacity...`: opacity must be finite and in `0.0..=1.0`.
- `invalid --line-width-px...`: line width must be finite and greater than zero.
- Solver focal-length failures: pass `--focal-length-mm`; automatic fallback does
  not guess a calibration value when matched-star data is insufficient.

## Bootstrap Verification

```bash
cargo metadata --format-version 1
cargo fmt --all -- --check
cargo test --workspace
PYTHONPATH=python python -m pytest python
```
