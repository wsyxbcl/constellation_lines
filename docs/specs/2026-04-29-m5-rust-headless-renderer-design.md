# M5 Rust Headless Renderer Design

Date: 2026-04-29

## Context

M1 established the `annotation.json` v0.1 schema. M2-M4 made the Python solver emit
schema-valid annotation JSON without drawing final images. The Rust workspace already
contains `annotation_schema` and a stub `render_core` crate.

M5 turns `render_core` into a usable headless renderer and adds a minimal CLI for
manual rendering. This milestone should provide the first full solver-to-renderer
vertical slice without introducing GPUI, masks, style editing, or Python drawing.

## Design Goal

Render constellation line overlays from `annotation.json` onto an edited JPEG/PNG and
write a composite PNG. The renderer must be usable without the future GPUI app and
must keep Python out of the rendering path.

M5 success is a deterministic, schema-driven headless render path for constellation
lines. Stars, labels, masks, glow, style presets, and interactive editing can follow
after the core renderer exists.

## Approach Options

### Recommended: `image` + `imageproc` In `render_core`, Small `render_cli`

Use the Rust `image` crate to load and save rasters, and `imageproc` to draw
anti-aliased line segments. Keep rendering logic in `render_core`, and add a small
workspace crate `render_cli` that parses paths and calls the core API.

This is the recommended M5 path because it is simple, established, easy to test, and
keeps the future GPUI integration independent of command-line parsing.

### Alternative: Pure `image` Drawing Only

Implement line rasterization manually over `image` buffers.

This avoids one dependency, but it increases algorithmic risk and would spend M5 on
low-level anti-aliasing instead of building the product boundary.

### Alternative: Use A Full 2D Graphics Stack

Use `tiny-skia`, `raqote`, or a similar vector rasterization library from the start.

This may be useful later for glow, labels, and richer style, but it is more API
surface than M5 needs. The renderer API should be designed so the backend can change
later if needed.

## Scope

M5 includes:

- Adding a real `render_core` API for loading an image and rendering constellation
  lines from an `AnnotationDocument`.
- Adding a minimal `RenderStyle` with line color, opacity, and width.
- Providing default style values when annotation style is missing.
- Rendering only `constellations.lines[].points_px` entries that are visible and have
  at least two points.
- Drawing each adjacent point pair in a line as an anti-aliased segment.
- Clipping or safely ignoring coordinates outside the image bounds without panicking.
- Writing composite PNG output.
- Adding a `render_cli` workspace crate with a `render` subcommand.
- Adding synthetic fixture tests that do not depend on real RAW files.
- Adding a manual smoke command that renders the existing real JPEG with a solver
  output annotation.

M5 excludes:

- Mask loading and mask-aware composition.
- Transparent overlay export.
- Label rendering.
- Detected/catalog star dot rendering.
- Glow or advanced styling.
- GPUI.
- Solver integration inside the renderer.
- Color-profile preservation and metadata round-tripping beyond documenting current
  behavior.
- Any change to `annotation.json` required fields.

## Crate Layout

Keep the workspace layout close to the existing roadmap:

```text
crates/
  annotation_schema/
  render_core/
  render_cli/
```

`render_core` owns:

- render options and default style;
- image buffer conversion;
- line rasterization;
- output writing helpers;
- tests over synthetic images and fixture annotations.

`render_cli` owns:

- argument parsing;
- loading JSON through `annotation_schema`;
- loading input image path;
- writing output path;
- process exit and error messages.

`render_cli` must not contain rendering algorithms.

## Core API

Recommended `render_core` public API:

```rust
pub struct RenderStyle {
    pub line_rgba: [u8; 4],
    pub line_width_px: f32,
}

impl Default for RenderStyle {
    fn default() -> Self {
        Self {
            line_rgba: [80, 180, 255, 220],
            line_width_px: 2.0,
        }
    }
}

pub struct RenderOptions {
    pub style: RenderStyle,
}

pub fn render_annotation_to_image(
    base: &DynamicImage,
    annotation: &AnnotationDocument,
    options: &RenderOptions,
) -> Result<RgbaImage, RenderError>;
```

The function returns a new image and does not mutate the caller's source image. This
keeps source-image immutability explicit and makes the API easy for GPUI to reuse.

## CLI Shape

Recommended command:

```bash
cargo run -p render_cli -- render \
  --image path/to/render.jpg \
  --annotation path/to/annotation.json \
  --output path/to/composite.png
```

M5 CLI uses default style only. CLI style overrides belong to M10. The core
`RenderStyle` type still exists so tests and later callers can pass explicit runtime
style without changing the annotation schema.

## Rendering Rules

- Coordinate frame is `render_image_top_left_px`.
- `x` increases right; `y` increases down.
- Use `annotation.image.width_px` and `annotation.image.height_px` as the expected
  image dimensions.
- If the loaded image dimensions differ from annotation dimensions, return a clear
  error in M5. Do not rescale or guess transforms.
- Skip invisible lines.
- Skip lines with fewer than two points. The Rust schema validator should already
  reject these, but render code should still be defensive.
- Draw every adjacent pair in `points_px` as one segment.
- Use alpha blending over the base image.
- Out-of-bounds points should not panic. Clipping can be delegated to the drawing
  backend if it behaves safely; otherwise render code should clamp or skip safely.

## Style

M5 should not design the full renderer style schema. It should use a small Rust
runtime `RenderStyle` and ignore `style.inline` for now unless it is trivial to parse
without new schema assumptions.

Default style:

- cyan-blue line color;
- high but not fully opaque alpha;
- `2.0px` line width.

This is enough to make outputs inspectable. Photographer-facing style controls belong
in later milestones.

## Error Handling

Define a small `RenderError` enum or error type covering:

- invalid annotation from `validate_basic()`;
- image dimension mismatch;
- image load failure;
- annotation JSON load/parse failure in CLI;
- output write failure.

CLI errors should be concise and should exit non-zero. The renderer should not panic
for malformed user input.

## Testing

Rust tests should cover:

- rendering a synthetic two-point line changes pixels on a blank image;
- invisible lines do not change pixels;
- dimension mismatch returns an error;
- out-of-bounds line coordinates do not panic;
- `render_core` can render `examples/fixtures/minimal_annotation.json` onto a matching
  synthetic image;
- `render_cli` can write a PNG from synthetic image and annotation fixtures.

Tests should avoid real RAW files. Tests may generate tiny temporary PNG files at
runtime.

Recommended verification commands:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
PYTHONPATH=python python -m pytest python
```

Optional manual smoke after implementation:

```bash
PYTHONPATH=python py312/bin/python -m solver_pipeline solve \
  example/022A7236.CR3 \
  example/022A7236.jpg \
  --focal-length-mm 20.5 \
  --k 1 \
  --output /tmp/constellation-lines-annotation-m5.json

cargo run -p render_cli -- render \
  --image example/022A7236.jpg \
  --annotation /tmp/constellation-lines-annotation-m5.json \
  --output /tmp/constellation-lines-composite-m5.png
```

Manual smoke success means the output file exists, opens as PNG, has the same
dimensions as the input render image, and differs from the input in line pixels.

## Roadmap Update

After implementation:

- mark M5 items complete only for the features actually shipped;
- leave masks to M6;
- leave GPUI to M7;
- leave labels, style controls, and export polish to M10 unless a narrow piece lands
  in M5;
- record verification commands and manual smoke status in `ROADMAP.md`.
