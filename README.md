# constellation-gpui

`constellation-gpui` is a preview build of a single-image constellation annotation
tool for wide-angle astrophotography.

It solves one RAW/render-image pair, writes a human-inspectable
`annotation.json`, renders initial PNG outputs, and opens a native GPUI preview
app for inspection, style tuning, and export.

## Preview Status

This branch is a usable preview, not a packaged product.

- Linux desktop development is the current target.
- Python still owns RAW loading and astronomy solving.
- Rust owns schema parsing, rendering, and the GPUI app.
- The boundary between them is `annotation.json`.
- The app opens existing images and annotations; users manage the Python solver
  environment separately.
- Mask editing and packaging installers are future work.

## Requirements

Install or provide:

- Rust and Cargo;
- Python 3.12 recommended;
- Python solver dependencies such as `rawpy`, `tetra3`/`cedar-solve`, `numpy`,
  `scipy`, and `Pillow`;
- a RAW or linear TIFF file plus a render JPEG/PNG with identical geometry.

If your Python environment is in `py312`, pass `--python-bin py312/bin/python` to
the workflow script.

## Quick Start

Use the integrated workflow script when you want solve, initial render, and GUI
launch in one command:

```bash
scripts/constellation_gpui.sh \
  --raw /path/to/input.ARW \
  --image /path/to/render.jpg \
  --output-dir /tmp/constellation-gpui-run \
  --focal-length-mm 21 \
  --python-bin py312/bin/python \
  --enable-tps
```

The script runs:

1. Python solver -> `annotation.json`;
2. Rust renderer -> initial `composite.png` and `overlay.png`;
3. GPUI app -> interactive preview and export.

Outputs:

```text
/tmp/constellation-gpui-run/annotation.json
/tmp/constellation-gpui-run/composite.png
/tmp/constellation-gpui-run/overlay.png
/tmp/constellation-gpui-run/gpui-composite.png  # written by GPUI Export
/tmp/constellation-gpui-run/gpui-overlay.png    # written by GPUI Export
/tmp/constellation-gpui-run/gpui-style.json     # written by GPUI Export
```

For command options:

```bash
scripts/constellation_gpui.sh --help
```

## Geometry Rules

The solver input and render JPEG/PNG must have identical geometry. The solver
input can be a camera RAW file or a linear TIFF. Do not crop, resize, rotate,
apply perspective correction, apply lens correction, or otherwise warp the render
image unless a later transform pipeline records that change.

Source RAW/TIFF/JPEG files are never modified. All generated files are written
to `--output-dir`.

## GPUI App

To open the app and choose files from the UI:

```bash
cargo run -p app_gpui
```

Choose `annotation.json` first. If the annotation records
`image.render_image_path`, the image opens automatically. If that field is
missing or stale, choose the render JPEG/PNG manually.

While viewing a project, use `Replace Image` to swap the background JPEG/PNG
without rerunning the solver. The replacement image must have the same pixel
dimensions and geometry as the annotation. Small centered crops are adapted for
camera JPEG variants such as a RAW solve at `7968 x 5320` and a JPEG at
`7960 x 5312`.

To open an existing solved annotation from a script:

```bash
cargo run -p app_gpui -- \
  --image /path/to/render.jpg \
  --annotation /tmp/constellation-gpui-run/annotation.json \
  --output-dir /tmp/constellation-gpui-run
```

The app supports:

- native file selection for the annotation and render image;
- background image replacement for same-geometry JPEG/PNG variants;
- image preview with constellation overlay;
- layer toggles for lines, detected stars, catalog stars, matches, and residuals;
- line width, opacity, and white/warm/cyan color presets;
- composite, overlay, and style export;
- diagnostics panel;
- Advanced Match Inspector for debugging only.

The Advanced Match Inspector does not refit TPS. If you toggle match usage and
save, stale TPS output is disabled in `annotation.json`.

## Common Failures

- `image dimensions do not match annotation`: RAW/render geometry assumptions were
  violated or the wrong render image was opened.
- `solver_pipeline: ... focal length ...`: pass `--focal-length-mm`; automatic
  focal-length fallback is intentionally conservative.
- `image does not exist`: check the explicit `--image` path or the path recorded
  in `annotation.json`.
- GPUI does not open: check that you are running from a desktop session with the
  required Linux graphics stack available.

## Developer Notes

The repository still contains the original Python prototype at the root. New
development happens through `python/solver_pipeline` and the Rust workspace
crates.

### Repository Layout

```text
crates/
  annotation_schema/   # serde types for annotation.json
  app_gpui/            # native preview app
  geometry_core/       # pure Rust geometry kernels
  render_cli/          # headless render CLI
  render_core/         # headless renderer
python/
  solver_pipeline/     # Python solver pipeline
examples/fixtures/     # small reproducible fixtures
example/               # existing sample RAW/JPEG files
data/                  # existing catalog and constellation-line data
```

### Separate Solver CLI

The integrated script is preferred for users, but the Python solver can still be
run directly:

```bash
PYTHONPATH=python python -m solver_pipeline solve \
  example/022A7236.CR3 \
  example/022A7236.jpg \
  --focal-length-mm 20.5 \
  --k 1 \
  --output /tmp/constellation-lines-annotation.json
```

The CLI writes `annotation.json`; it does not draw into the JPEG.

The first positional input may also be a linear `.tif` or `.tiff`. TIFF solving
uses the TIFF pixels directly, taking the green channel for RGB data and the
single plane for grayscale data.

Pixel size precedence is:

1. `--pixel-size-mm`
2. `--sensor` heuristic
3. legacy fallback

M2 does not use EXIF lens databases or camera databases for pixel size.

### Separate Render CLI

The Rust renderer can also be run directly:

```bash
cargo run -p render_cli -- render \
  --annotation /tmp/constellation-lines-smoke/annotation.json \
  --output /tmp/constellation-lines-smoke/composite.png \
  --overlay-output /tmp/constellation-lines-smoke/overlay.png \
  --line-width-px 2.0 \
  --line-opacity 0.8
```

Pass `--image <path>` to override the image recorded in the annotation.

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

## Bootstrap Verification

```bash
cargo metadata --format-version 1
cargo fmt --all -- --check
cargo test --workspace
PYTHONPATH=python python -m pytest python
```
