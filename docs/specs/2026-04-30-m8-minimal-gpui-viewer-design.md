# M8 Minimal GPUI Viewer And Debug Shell Design

## Summary

M8 creates the first native viewer for the single-image workflow. The app opens a
render image and `annotation.json`, displays the image with constellation overlay,
and exposes enough diagnostics to inspect solve quality without reading JSON by
hand. It is a viewer and debug shell, not an editor.

The implementation should keep all rendering reusable through `render_core`.
Interactive match editing, masks, style editor polish, and running the Python
solver from the GUI remain later milestones.

## Goals

- Add a Rust `app_gpui` workspace crate.
- Open a render JPEG/PNG and an `annotation.json` file.
- Render a preview using the existing headless renderer.
- Show layer toggles for:
  - constellation lines;
  - detected matched stars;
  - projected catalog stars;
  - matched-star links;
  - residual vectors.
- Add basic pan and zoom.
- Show a compact diagnostics panel:
  - image dimensions;
  - matched star count;
  - residual vector count;
  - `rms_before_tps_px`;
  - `rms_after_tps_px`;
  - `max_residual_px`;
  - TPS enabled/fitted/skipped status from annotation fields and diagnostics.
- Export composite and transparent overlay through existing `render_core` code.

## Non-Goals

- Do not run the Python solver from GPUI in M8.
- Do not edit matches, disable control points, recompute TPS, or mutate
  `annotation.json`.
- Do not add mask editing or mask-aware composition.
- Do not build a full style editor. M8 may use the renderer default style.
- Do not add labels, glow, star catalog search, or constellation-name rendering.
- Do not attempt color-management or ICC preservation.
- Do not block on packaging.

## Dependency Strategy

M8 should add `crates/app_gpui` and keep it isolated from `render_core`.

Preferred dependency path:

- Use GPUI pinned to a specific upstream Zed/GPUI git revision if no crates.io
  release is available.
- Record the pin in `ROADMAP.md` or crate comments.
- Keep the first crate binary-only and minimal.

If GPUI dependency resolution is blocked by network, system packages, or API churn,
M8 may land a compile-time feature-gated shell and a documented blocker, but should
not fake a completed viewer. The completion standard requires an actual native
window opening a fixture or real sample.

## App Inputs

M8 accepts explicit paths rather than a project file:

```bash
cargo run -p app_gpui -- \
  --image /tmp/constellation-lines-dsc03748/render.jpg \
  --annotation /tmp/constellation-lines-dsc03748/tps/annotation.json
```

If `--image` is omitted, the app may infer it from
`annotation.image.render_image_path` using the same relative-path rule as
`render_cli`: relative paths resolve from the annotation file's parent directory.

If either file is missing or dimensions mismatch, the app should show a clear error
view and return a non-zero startup error when possible.

## Rendering Model

The app should load:

- base image as `image::DynamicImage`;
- annotation as `annotation_schema::AnnotationDocument`;
- overlay/composite preview from `render_core`.

Layer toggles need debug geometry beyond current `render_core` line rendering. M8
should not complicate `render_core` with GUI-only toggles unless the functions are
headless and testable. Preferred split:

- `render_core`: keep production composite and overlay rendering for constellation
  lines.
- `app_gpui`: draw debug stars and residual vectors in the view layer.

Coordinates remain render-image top-left pixels. Pan/zoom transforms are view-only
and must not mutate annotation coordinates.

## Visual Design

This is an operational tool for debugging and finishing a single photograph, so the
first screen should be the workspace itself:

- central image viewport;
- compact top toolbar for open/export actions and zoom;
- right diagnostics/layers panel;
- no marketing page, hero, cards-within-cards, or decorative background.

Layer controls should be checkboxes/toggles:

- Lines;
- Detected;
- Catalog;
- Matches;
- Residuals.

Debug colors for M8:

- constellation lines: renderer default white;
- detected stars: small green circles;
- projected catalog stars: small amber crosses or circles;
- matched-star links: blue lines from projected catalog position to detected
  position;
- residual vectors: red lines from projected catalog position to detected position.

These debug colors are viewer-only defaults and do not define the long-term style
schema.

## Diagnostics Panel

The panel should summarize stable schema fields and selected solver messages.

Required values:

```text
image: WIDTH x HEIGHT
matched stars: N
residual vectors: N
rms before TPS: VALUE or none
rms after TPS: VALUE or none
max residual: VALUE or none
TPS: enabled/fitted/disabled/skipped
centroid order: xy/yx/ambiguous/unknown
```

TPS status rules:

- `projection.residual_correction.enabled=true` and model is
  `thin_plate_spline`: fitted.
- `projection.residual_correction.enabled=false` and solver messages contain
  `tps: disabled`: disabled.
- solver messages contain `tps: skipped reason=...`: skipped with that reason.
- otherwise unknown.

## Export Behavior

M8 export actions should call the same internal functions as `render_cli`:

- composite PNG: `render_composite()`;
- transparent overlay PNG: `render_overlay()`.

M8 does not need a polished file picker if that adds significant GPUI complexity.
A deterministic default export beside the annotation file is acceptable for the
first slice:

```text
<annotation_dir>/gpui-composite.png
<annotation_dir>/gpui-overlay.png
```

The UI should report success/failure clearly.

## Testing

Headless tests should cover logic that does not require opening a native window:

- CLI argument parsing and image path inference;
- annotation summary extraction;
- TPS status extraction from annotation and solver messages;
- dimension mismatch error formatting;
- export path selection;
- render/export function integration on the existing fixture.

Manual verification is required for the native app:

- open the real sample image and annotation;
- verify pan/zoom works;
- verify layer toggles hide/show lines, detected stars, catalog stars, matches,
  and residual vectors;
- verify diagnostics values match the JSON;
- verify composite and overlay export files are written and open as PNGs.

## Completion Criteria

- `cargo run -p app_gpui -- --image ... --annotation ...` opens a native window.
- The image and constellation-line overlay are visible.
- Detected stars, catalog stars, matches, and residual vectors can be toggled.
- Diagnostics panel displays matched count and RMS/max residual values.
- Export writes composite and overlay PNGs through `render_core`.
- `cargo test --workspace` passes.
- Existing CLI and solver tests continue to pass.

## Known Risks

- GPUI API setup may require pinning a git revision and adapting to current Zed
  internals.
- Native window verification is manual in M8; automated screenshot checks can be
  added later if app startup stabilizes.
- Debug overlays may need performance tuning for very large images, but the first
  target is correctness and usability on one image at a time.
