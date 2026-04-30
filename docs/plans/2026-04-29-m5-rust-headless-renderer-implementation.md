# M5 Rust Headless Renderer Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a headless Rust renderer that renders constellation-line overlays from `annotation.json` and writes composite PNG output through a small CLI.

**Architecture:** `render_core` owns overlay rendering, alpha compositing, style, and render errors. `render_cli` owns argument parsing and filesystem IO, then calls `render_core`; no rendering algorithms live in CLI code.

**Tech Stack:** Rust workspace, `annotation_schema`, `image`, `tiny-skia`, `thiserror`, `tempfile` for tests, Python solver only for optional manual smoke.

---

## Files

- Modify: `Cargo.toml`
  - Add `crates/render_cli` to workspace members.
- Modify: `crates/render_core/Cargo.toml`
  - Add `image`, `tiny-skia`, `thiserror`, and `tempfile` dev dependency.
- Replace: `crates/render_core/src/lib.rs`
  - Define `RenderStyle`, `RenderOptions`, `RenderError`, `render_overlay()`, and `render_composite()`.
- Create: `crates/render_cli/Cargo.toml`
- Create: `crates/render_cli/src/main.rs`
  - Parse `render --image --annotation --output --line-width-px --line-opacity`.
- Modify: `ROADMAP.md`
  - Record exact M5 scope and verification results.

## Task 1: `render_core` Overlay And Composite

- [x] **Step 1: Write failing render_core tests**

Replace the bootstrap test in `crates/render_core/src/lib.rs` with tests for:

- `render_overlay()` on an empty annotation returns all-transparent pixels.
- `render_overlay()` on a known line returns at least one non-transparent pixel.
- `render_composite()` changes the base image under a known line.
- dimension mismatch returns `RenderError::DimensionMismatch`.
- out-of-bounds segments do not panic.
- fixture annotation renders onto a matching synthetic image.

- [x] **Step 2: Run render_core tests and confirm RED**

Run:

```bash
cargo test -p render_core
```

Expected: fails because `render_overlay`, `render_composite`, and render types do not exist.

- [x] **Step 3: Implement render_core**

Add dependencies, implement transparent overlay with `tiny-skia::Pixmap`, convert to `image::RgbaImage`, and alpha-composite overlay over `DynamicImage`.

- [x] **Step 4: Run render_core tests and confirm GREEN**

Run:

```bash
cargo test -p render_core
```

Expected: all render_core tests pass.

## Task 2: `render_cli`

- [x] **Step 1: Write failing CLI integration test**

Create a test in `crates/render_cli/src/main.rs` that uses the binary entry helper with temporary synthetic image and annotation files. It should assert a PNG output is written and opens with the expected dimensions.

- [x] **Step 2: Run CLI tests and confirm RED**

Run:

```bash
cargo test -p render_cli
```

Expected: fails until `render_cli` crate and command implementation exist.

- [x] **Step 3: Implement render_cli**

Add the crate to the workspace. Implement minimal manual argument parsing for:

```bash
render --image <path> --annotation <path> --output <path> --line-width-px <f32> --line-opacity <f32>
```

Load annotation with `serde_json`, validate with `validate_basic()`, load image with `image`, call `render_composite()`, save PNG.

- [x] **Step 4: Run CLI tests and confirm GREEN**

Run:

```bash
cargo test -p render_cli
```

Expected: CLI tests pass.

## Task 3: Verification, Smoke, Roadmap, Commit

- [x] **Step 1: Run full verification**

Run:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
PYTHONPATH=python python -m pytest python
```

- [x] **Step 2: Run manual M5 smoke**

Run solver, then render:

```bash
PYTHONPATH=python py312/bin/python -m solver_pipeline solve example/022A7236.CR3 example/022A7236.jpg --focal-length-mm 20.5 --k 1 --output /tmp/constellation-lines-annotation-m5.json
cargo run -p render_cli -- render --image example/022A7236.jpg --annotation /tmp/constellation-lines-annotation-m5.json --output /tmp/constellation-lines-composite-m5.png
```

Check that output is PNG, matches input dimensions, and differs from the input.

- [x] **Step 3: Update `ROADMAP.md`**

Mark only shipped M5 line-renderer/composite scope complete. Leave masks, transparent overlay export, labels, stars, glow, GPUI, and style polish for later milestones.

- [x] **Step 4: Commit**

Run:

```bash
git add Cargo.toml ROADMAP.md docs/plans/2026-04-29-m5-rust-headless-renderer-implementation.md crates/render_core crates/render_cli
git commit -m "feat: add headless constellation renderer"
```
