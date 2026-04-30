# M8 Minimal GPUI Viewer Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a minimal GPUI viewer/debug shell that opens a render image plus `annotation.json`, previews overlays, shows diagnostics, and exports composite/overlay PNGs.

**Architecture:** Add a new `crates/app_gpui` crate. Keep testable loading, diagnostics, preview rendering, path inference, and export logic in a headless library module; keep GPUI-specific code in the binary entry point.

**Tech Stack:** Rust workspace, `annotation_schema`, `render_core`, `image`, `gpui 0.2.2`, `thiserror`.

---

### Task 1: Workspace Crate And Headless Tests

**Files:**
- Modify: `Cargo.toml`
- Create: `crates/app_gpui/Cargo.toml`
- Create: `crates/app_gpui/src/lib.rs`

- [x] Add `app_gpui` to workspace members.
- [x] Add tests for CLI argument parsing and image-path inference.
- [x] Add tests for diagnostics/TPS status extraction.
- [x] Add tests for export path selection.
- [x] Add tests for preview/export rendering on the committed fixture.
- [x] Run `cargo test -p app_gpui` for the headless tests.

### Task 2: Headless Viewer Core

**Files:**
- Modify: `crates/app_gpui/src/lib.rs`

- [x] Implement `ViewerArgs`, `ViewerProject`, `LayerState`, and `DiagnosticsSummary`.
- [x] Implement `load_project()` with annotation parse, basic validation, image path inference, and dimension checks.
- [x] Implement `render_preview_png()` with constellation lines plus optional debug detected/catalog/matches/residual overlays.
- [x] Implement `export_outputs()` using `render_core::render_composite()` and `render_core::render_overlay()`.
- [x] Run `cargo test -p app_gpui` and confirm the headless core passes.

### Task 3: GPUI Shell

**Files:**
- Create: `crates/app_gpui/src/main.rs`

- [x] Create a GPUI `ViewerApp` view that displays the generated preview PNG.
- [x] Add compact toolbar buttons for zoom, pan, layer toggles, and export.
- [x] Add a right diagnostics panel with matched counts and residual metrics.
- [x] Use deterministic preview/export files beside the annotation or in `/tmp`.
- [x] Run `cargo build -p app_gpui`.

### Task 4: Verification And Roadmap

**Files:**
- Modify: `ROADMAP.md`

- [x] Run `cargo fmt --all -- --check`.
- [x] Run `cargo clippy --workspace --all-targets -- -D warnings`.
- [x] Run `cargo test --workspace`.
- [x] Run `PYTHONPATH=python python -m pytest python`.
- [x] Launch the app on `/tmp/constellation-lines-dsc03748/tps-after-quality/annotation.json` and verify the process enters the event loop and writes a preview image.
- [x] Record verification notes in `ROADMAP.md`.
- [x] Commit the implementation.
