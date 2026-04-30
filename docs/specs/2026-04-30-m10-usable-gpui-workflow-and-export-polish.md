# M10 Usable GPUI Workflow And Export Polish Design

## Summary

M10 makes the GPUI app more usable for the current single-image workflow. The app
should remain an image-first workspace, but it needs basic style controls,
predictable export paths, clearer status messages, and README usage instructions.

M10 does not add masks, solver launch, file pickers, full match editing, or dense
diagnostics charts.

## Goals

- Keep the central image preview as the first screen.
- Add minimal overlay style controls:
  - line width increase/decrease;
  - line opacity increase/decrease;
  - color preset buttons for white, warm, and cyan.
- Apply the active style to preview, composite export, and overlay export.
- Add `--output-dir <path>` so exports can be written outside the annotation
  directory.
- Continue using deterministic export filenames:
  - `gpui-composite.png`;
  - `gpui-overlay.png`;
  - `gpui-style.json`.
- Save active style as a separate JSON file, not inside `annotation.json`.
- Display active export directory and style values in the side panel.
- Keep Advanced Match Inspector secondary and avoid expanding manual match editing.
- Document GPUI launch and output behavior in README.

## Non-Goals

- Do not add a native file picker in M10.
- Do not add mask support.
- Do not add labels, glow, or constellation names.
- Do not run the Python solver from GPUI.
- Do not refit TPS in Rust.
- Do not alter annotation schema v0.1.

## Style Model

M10 uses a viewer-local style state:

```text
line_rgb: [u8; 3]
line_opacity: f32
line_width_px: f32
```

Defaults match `render_core`:

```text
line_rgb = [255, 255, 255]
line_opacity = 0.8
line_width_px = 2.0
```

Controls clamp values:

- opacity: `0.05..=1.0`, step `0.05`;
- line width: `0.5..=8.0`, step `0.5`.

The saved `gpui-style.json` is intentionally separate from `annotation.json`:

```json
{
  "line_rgb": [255, 255, 255],
  "line_opacity": 0.8,
  "line_width_px": 2.0
}
```

## Export Paths

If `--output-dir` is provided, exports are written there. Otherwise exports are
written beside the annotation.

The app should create the output directory if needed. It should not overwrite the
source image or mutate user RAW/JPEG files.

## Testing

Headless tests should cover:

- `ViewerArgs` parses optional `--output-dir`;
- export paths use `--output-dir` when provided;
- style clamping for width and opacity;
- preview/export use active style;
- style JSON is written separately and is valid JSON.

Manual verification:

- open a real sample;
- change style controls and see the preview update;
- export composite/overlay/style;
- verify files are written to the intended output directory.

## Completion Criteria

- GPUI app has basic style controls.
- Preview and export use the active style.
- `--output-dir` changes export location.
- Style is saved separately.
- README documents GPUI usage.
- Existing solver and renderer checks pass.
