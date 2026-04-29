# M0 Bootstrap Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Establish the initial Rust workspace, Python package stub, repository docs, fixture layout, and roadmap state for M0.

**Architecture:** Keep the existing Python prototype at the repository root for now. Add a Rust workspace with small crate boundaries for schema, geometry, and headless rendering, plus a `python/solver_pipeline` package stub for later solver decoupling.

**Tech Stack:** Rust 2021 edition, Cargo workspace, Python package import stub, Markdown repository docs.

---

## File Structure

- Create `Cargo.toml`: root Rust workspace manifest.
- Create `crates/annotation_schema/Cargo.toml` and `crates/annotation_schema/src/lib.rs`: schema crate boundary with a version helper and test.
- Create `crates/geometry_core/Cargo.toml` and `crates/geometry_core/src/lib.rs`: geometry crate boundary with a radians helper and test.
- Create `crates/render_core/Cargo.toml` and `crates/render_core/src/lib.rs`: renderer crate boundary depending on `annotation_schema`.
- Create `python/solver_pipeline/__init__.py`: importable package stub.
- Create `examples/fixtures/README.md`: future fixture conventions.
- Modify `README.md`: project overview and v1 architecture.
- Modify `.gitignore`: Python, Rust, generated image, local fixture, and environment ignores.
- Modify `ROADMAP.md`: mark M0 progress and verification.

## Task 1: Rust Workspace Tests First

- [ ] Create crate manifests and tests that reference the intended public helpers:

```rust
#[test]
fn reports_annotation_schema_version() {
    assert_eq!(annotation_schema_version(), "0.0.0-bootstrap");
}
```

```rust
#[test]
fn converts_degrees_to_radians() {
    assert!((degrees_to_radians(180.0) - std::f64::consts::PI).abs() < 1e-12);
}
```

```rust
#[test]
fn reports_renderer_backend_name() {
    assert_eq!(renderer_backend(), "headless-bootstrap");
}
```

- [ ] Run `cargo test --workspace`.

Expected: FAIL because the helper functions are not implemented yet.

## Task 2: Rust Workspace Implementation

- [ ] Implement minimal helper functions in each crate.
- [ ] Run `cargo test --workspace`.

Expected: PASS.

- [ ] Run `cargo fmt --all -- --check`.

Expected: PASS.

- [ ] Run `cargo metadata --format-version 1`.

Expected: PASS and include all three workspace crates.

## Task 3: Python Package Stub

- [ ] Create `python/solver_pipeline/__init__.py` with `__version__ = "0.0.0-bootstrap"`.
- [ ] Run `PYTHONPATH=python python -c "import solver_pipeline; print(solver_pipeline.__version__)"`.

Expected: prints `0.0.0-bootstrap`.

## Task 4: Repository Documentation

- [ ] Add `README.md` with the current bootstrap status, v1 architecture, geometry assumptions, and verification commands.
- [ ] Add `examples/fixtures/README.md` with fixture policy.
- [ ] Extend `.gitignore` for Python caches, Rust targets, virtual environments, generated outputs, and private local fixtures while keeping existing committed examples.

## Task 5: Roadmap Tracking

- [ ] Update `ROADMAP.md` M0 checklist to reflect implemented scaffold.
- [ ] Move completed user decisions out of pending `User Work` where the user has already answered them.
- [ ] Record verification commands and outcomes under M0.

## Task 6: Final Verification And Commit

- [ ] Run:

```bash
cargo metadata --format-version 1
cargo fmt --all -- --check
cargo test --workspace
PYTHONPATH=python python -c "import solver_pipeline; print(solver_pipeline.__version__)"
```

Expected: all commands pass.

- [ ] Commit implementation:

```bash
git add AGENTS.md ROADMAP.md README.md .gitignore Cargo.toml crates python examples/fixtures docs/plans/2026-04-29-m0-bootstrap-implementation.md
git commit -m "chore: bootstrap workspace"
```
