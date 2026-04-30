# M9 Advanced Match Inspector Design

## Summary

M9 adds an advanced matched-star inspector to the GPUI viewer. It is primarily a
debug view for inspecting matched star pairs and residual data; it is not the main
photographer workflow and should not grow into a full manual match editor without
a TPS recompute path.

M9 does not run the Python solver or fit a new TPS model inside Rust. If the
advanced toggle is used, the app marks existing TPS-derived metrics as stale.
This must be visible in the UI so users do not confuse match metadata edits with
image recalibration.

## Goals

- Show matched star diagnostics in the GPUI side panel.
- Track a selected match index.
- Allow stepping through matches with previous/next controls.
- Allow toggling `stars.matches[].used_for_fit`.
- Keep `diagnostics.residual_vectors[].used_for_fit` synchronized by catalog id.
- Recompute:
  - active match count;
  - active residual vector count;
  - `quality.rms_before_tps_px`;
  - `quality.max_residual_px`.
- Clear or invalidate `quality.rms_after_tps_px` after local match edits because
  Rust M9 does not refit TPS.
- Add a stable diagnostic message when local match usage changes:
  `match_editor: updated used_for_fit active=N total=M tps_stale=true`.
- Save edited `annotation.json` atomically with a clear warning that TPS is not
  refitted and old TPS output is disabled.
- Refresh preview and diagnostics after edits.

## Non-Goals

- Do not add Python solver launch from GPUI in M9.
- Do not refit TPS in Rust.
- Do not resample constellation lines after match edits.
- Do not mutate source RAW/JPEG files.
- Do not add a full table widget, lasso selection, drag editing, or manual match
  creation.
- Do not introduce annotation schema v0.2.
- Do not add masks or style controls in M9.

## Data Model

M9 uses existing v0.1 fields:

```text
stars.matches[].used_for_fit
diagnostics.residual_vectors[].used_for_fit
quality.rms_before_tps_px
quality.rms_after_tps_px
quality.max_residual_px
diagnostics.solver_messages
```

Residual metrics are computed from `stars.matches[].residual_px` for matches with
`used_for_fit=true`. If a match has no `residual_px`, it is skipped for RMS/max
calculation but still counts as a match.

Residual vector usage is synchronized by `catalog_id`. If duplicate catalog ids
appear, all matching residual vectors receive the same `used_for_fit` value. The
Python pipeline currently emits one match per catalog id for real samples.

## TPS Staleness

When a match edit occurs:

- `quality.rms_after_tps_px` is set to `null`;
- `projection.residual_correction.enabled` is set to `false` when present;
- `projection.residual_correction.model` remains unchanged for provenance;
- `diagnostics.solver_messages` receives or replaces a message with prefix
  `match_editor: updated used_for_fit`.

This avoids claiming that an old TPS fit still matches the active control set.

## UI

The M9 side panel should add a compact section titled `Advanced Match Inspector`:

```text
Match I / N
detected: detected-123
catalog: hip-456
used for fit: yes/no
residual: 2.314 px
```

Controls:

- `Prev Match`
- `Next Match`
- `Toggle Use`
- `Save Annotation`

The existing layer toggles stay unchanged.

The section must show a warning near the controls:

```text
Toggle Use does not refit TPS; saving disables stale TPS.
```

M9 does not need a scrollable table. Previous/next navigation is enough for an
advanced inspection escape hatch.

## Persistence

`save_annotation(project)` writes to a temporary file beside the annotation and
then atomically replaces the original path. This matches the solver CLI's
half-write avoidance behavior.

Failure messages should surface in the GPUI status line.

## Testing

Headless Rust tests should cover:

- recomputing RMS/max from active matches;
- toggling a match updates `stars.matches[].used_for_fit`;
- toggling a match synchronizes residual vector usage;
- toggling invalidates stale TPS after metrics change;
- saving annotation writes schema-valid JSON;
- selected match navigation clamps or wraps deterministically.

Manual verification:

- open a real sample in GPUI;
- use Next/Prev to inspect several matches;
- toggle a match and verify diagnostics update;
- save annotation;
- reopen the saved annotation and verify the edited `used_for_fit` state remains.

## Completion Criteria

- Advanced Match Inspector is visible in the GPUI panel.
- Match usage can be toggled.
- Diagnostics update after a toggle.
- Edited annotation can be saved.
- The UI warns that saving after match edits disables stale TPS and does not
  recalibrate the image.
- Reopened annotation preserves edited match usage.
- `cargo test -p app_gpui` passes.
- Workspace Rust and Python checks continue to pass.
