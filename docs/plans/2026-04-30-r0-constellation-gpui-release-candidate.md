# R0 Constellation GPUI Release Candidate Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Prepare the `constellation-gpui` branch as a usable preview release with a single workflow script and user-facing README.

**Architecture:** Keep the internal Python/Rust boundary at `annotation.json`, but provide a shell script that sequences Python solve, Rust render, and GPUI launch. Keep packaging notes explicit rather than pretending this is a full installer.

**Tech Stack:** Bash, Python solver package, Rust workspace CLIs, GPUI app.

---

### Task 1: Branch And Release Scope

**Files:**
- Modify: `ROADMAP.md`
- Create: `docs/specs/2026-04-30-r0-constellation-gpui-release-candidate.md`

- [x] Create and switch to the `constellation-gpui` branch.
- [x] Define R0 release scope.
- [x] Add R0 release checklist to `ROADMAP.md`.

### Task 2: Integrated Workflow Script

**Files:**
- Create: `scripts/constellation_gpui.sh`

- [x] Add argument parsing for `--raw`, `--image`, `--output-dir`, `--focal-length-mm`, `--python-bin`, `--enable-tps`, style flags, and skip flags.
- [x] Run Python solver to `annotation.json`.
- [x] Run `render_cli` to `composite.png` and `overlay.png`.
- [x] Launch `app_gpui` unless `--no-gui` is passed.
- [x] Print every output path.
- [x] Add `bash -n` verification.

### Task 3: User-Facing README

**Files:**
- Modify: `README.md`

- [x] Add preview-release positioning.
- [x] Add dependency setup notes.
- [x] Add one-command workflow.
- [x] Add generated output list.
- [x] Move developer/bootstrap details below user workflow.
- [x] Document limitations.

### Task 4: Verification And Commit

- [x] Run `bash -n scripts/constellation_gpui.sh scripts/smoke_real_sample.sh`.
- [x] Run `scripts/constellation_gpui.sh --help`.
- [x] Run `cargo fmt --all -- --check`.
- [x] Run `cargo test --workspace`.
- [x] Run `PYTHONPATH=python python -m pytest python`.
- [x] Commit release-candidate integration.
