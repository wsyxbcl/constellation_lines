# M10 Usable GPUI Workflow And Export Polish Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make the GPUI app more usable by adding minimal style controls, export directory support, separate style export, and README usage instructions.

**Architecture:** Keep style/export path logic in `crates/app_gpui/src/lib.rs` for tests. Keep GPUI-specific controls in `crates/app_gpui/src/main.rs`. Continue using `render_core` for composite and overlay rendering.

**Tech Stack:** Rust workspace, GPUI, `render_core`, `annotation_schema`, `serde_json`.

---

### Task 1: Headless Style And Export Core

**Files:**
- Modify: `crates/app_gpui/src/lib.rs`

- [x] Extend `ViewerArgs` with optional `output_dir`.
- [x] Parse `--output-dir <path>`.
- [x] Add `ViewerStyle` with render defaults.
- [x] Add clamped style adjustment helpers.
- [x] Update export path selection to honor `output_dir`.
- [x] Update preview/export helpers to accept active style.
- [x] Add `save_style_atomic()`.
- [x] Add unit tests for args, export paths, style clamping, active style rendering, and style JSON.

### Task 2: GPUI Style Controls

**Files:**
- Modify: `crates/app_gpui/src/main.rs`

- [x] Add `ViewerStyle` state to `ViewerApp`.
- [x] Add width +/- controls.
- [x] Add opacity +/- controls.
- [x] Add white/warm/cyan color preset controls.
- [x] Show active style values and output directory in the side panel.
- [x] Make Export write composite, overlay, and style JSON.
- [x] Ensure preview refresh uses active style.

### Task 3: README And Roadmap

**Files:**
- Modify: `README.md`
- Modify: `ROADMAP.md`

- [x] Document GPUI launch with `--image`, `--annotation`, and optional `--output-dir`.
- [x] Document exported files.
- [x] Mark M10 checklist items complete.
- [x] Record verification commands and outcomes.

### Task 4: Verification

- [x] Run `cargo fmt --all -- --check`.
- [x] Run `cargo clippy --workspace --all-targets -- -D warnings`.
- [x] Run `cargo test --workspace`.
- [x] Run `PYTHONPATH=python python -m pytest python`.
- [x] Launch app smoke on a real sample.
- [x] Commit the implementation.
