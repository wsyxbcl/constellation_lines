# M9 Advanced Match Inspector Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add an advanced matched-star inspector to the GPUI app, including match navigation, explicit `used_for_fit` toggling, residual metric recomputation, stale-TPS warning, and atomic annotation saving.

**Architecture:** Keep annotation editing logic in `crates/app_gpui/src/lib.rs` so it can be unit tested without opening a native window. Keep `crates/app_gpui/src/main.rs` focused on controls, status text, preview refresh, and save actions.

**Tech Stack:** Rust workspace, `annotation_schema`, `serde_json`, `image`, GPUI.

---

### Task 1: Headless Match Editing Core

**Files:**
- Modify: `crates/app_gpui/src/lib.rs`

- [x] Add `MatchSummary` for selected match display.
- [x] Add `match_summary(annotation, index) -> Option<MatchSummary>`.
- [x] Add `toggle_match_used_for_fit(annotation, index) -> Result<MatchEditSummary, ViewerError>`.
- [x] Recompute `quality.rms_before_tps_px` and `quality.max_residual_px` from active match residuals.
- [x] Synchronize `diagnostics.residual_vectors[].used_for_fit` by catalog id.
- [x] Invalidate stale TPS by clearing `quality.rms_after_tps_px` and disabling `projection.residual_correction.enabled`.
- [x] Add tests for summary extraction, metric recompute, residual vector sync, TPS invalidation, and invalid index errors.

### Task 2: Atomic Annotation Save

**Files:**
- Modify: `crates/app_gpui/src/lib.rs`

- [x] Add `save_annotation_atomic(project) -> Result<(), ViewerError>`.
- [x] Write pretty JSON to a temporary file beside the annotation.
- [x] Validate basic schema before writing.
- [x] Replace the original annotation path atomically.
- [x] Add a test that saves and reparses schema-valid JSON with edited match state.

### Task 3: GPUI Advanced Match Inspector

**Files:**
- Modify: `crates/app_gpui/src/main.rs`

- [x] Add `selected_match_index` to `ViewerApp`.
- [x] Add previous/next match controls with deterministic wraparound.
- [x] Add `Toggle Use` control that calls the headless edit function.
- [x] Add `Save Annotation` control.
- [x] Display detected id, catalog id, used state, and residual length for the selected match.
- [x] Label the section as advanced and warn that saving does not refit TPS.
- [x] Refresh preview and diagnostics after match edits.
- [x] Run `cargo build -p app_gpui`.

### Task 4: Verification And Roadmap

**Files:**
- Modify: `ROADMAP.md`

- [x] Run `cargo fmt --all -- --check`.
- [x] Run `cargo clippy --workspace --all-targets -- -D warnings`.
- [x] Run `cargo test --workspace`.
- [x] Run `PYTHONPATH=python python -m pytest python`.
- [x] Launch the app on a real sample and verify it reaches the event loop.
- [x] Record verification notes in `ROADMAP.md`.
- [ ] Commit the implementation.
