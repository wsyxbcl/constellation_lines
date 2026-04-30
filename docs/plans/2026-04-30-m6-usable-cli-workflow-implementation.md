# M6 Usable CLI Workflow And Overlay Export Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Make the existing solver and renderer usable from the README for a real sample, including transparent overlay export and clear CLI errors.

**Architecture:** Keep the Python solver and Rust renderer separated by `annotation.json`. Extend only the Rust render CLI and documentation; do not change annotation schema v0.1 or the solver core.

**Tech Stack:** Rust `render_cli`, Rust `render_core`, Python solver CLI, Bash smoke script.

---

### Task 1: Roadmap And CLI Tests

**Files:**
- Modify: `ROADMAP.md`
- Modify: `crates/render_cli/src/main.rs`

- [x] Replace M6 with "Usable CLI Workflow And Overlay Export".
- [x] Move render-coordinate star matching and GPUI milestones later.
- [x] Add failing tests for inferred image path, `--overlay-output`, invalid style args, missing image, and dimension mismatch.
- [x] Run `cargo test -p render_cli` and confirm the new tests fail before implementation.

### Task 2: Render CLI Implementation

**Files:**
- Modify: `crates/render_cli/src/main.rs`

- [x] Make `--image` optional and infer it from `annotation.image.render_image_path` when omitted.
- [x] Resolve relative inferred image paths against the annotation file's parent directory.
- [x] Add `--overlay-output <path>` and write a transparent PNG through `render_core::render_overlay`.
- [x] Validate `--line-opacity` as finite `0.0..=1.0`.
- [x] Validate `--line-width-px` as finite and greater than zero.
- [x] Return clear errors for missing image, dimension mismatch, and invalid style args.
- [x] Run `cargo test -p render_cli` and confirm tests pass.

### Task 3: README And Smoke Script

**Files:**
- Modify: `README.md`
- Create: `scripts/smoke_real_sample.sh`

- [x] Document the end-to-end sample workflow: solve, render composite, render overlay.
- [x] Document geometry constraints and common failures.
- [x] Record recommended real-sample style values.
- [x] Add a smoke script that writes `annotation.json`, `composite.png`, and `overlay.png`.
- [x] Run `bash -n scripts/smoke_real_sample.sh`.

### Task 4: Verification And Commit

**Files:**
- Modify: `ROADMAP.md`

- [x] Run `cargo fmt --all -- --check`.
- [x] Run `cargo clippy --workspace --all-targets -- -D warnings`.
- [x] Run `cargo test --workspace`.
- [x] Run `PYTHONPATH=python python -m pytest python`.
- [x] Run the smoke script with the local `py312` environment.
- [x] Record verification notes in `ROADMAP.md`.
- [x] Commit the M6 changes.
