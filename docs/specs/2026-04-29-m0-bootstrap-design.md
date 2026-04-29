# M0 Bootstrap Design

Date: 2026-04-29

## Context

The repository currently contains a working Python prototype with a CLI entry point,
`FishEyeImage`, bundled constellation/catalog data, and sample RAW/JPEG pairs. The
roadmap defines a v1 architecture where Python remains responsible for solving and
Rust owns schema validation, rendering, mask composition, and the later GPUI app.

M0 should establish the repository shape without mixing in solver decoupling or
renderer implementation. The first implementation patch should be small, easy to
review, and safe for the existing prototype.

## Decisions

- Use `constellation-lines` as the repository and Rust workspace identity.
- Keep existing sample files in the repository for now.
- Do not add a license file in M0.
- Bootstrap only M0 before moving to annotation schema work.
- Do not preserve the old CLI as a long-term compatibility contract.
- Assume v1 RAW/JPEG inputs share identical geometry: no crop, resize, rotation,
  perspective correction, or lens correction.
- Plan for the GPUI app to eventually launch the Python solver, but do not include
  that integration in M0.
- Add only necessary tests for scaffolded crates and package imports.
- Stay on the current branch unless a later change needs isolation.
- Commit at coherent milestones.

## Scope

M0 will create the project skeleton and documentation needed for future milestones.
It will not move or rewrite the existing Python prototype. The old files can remain
at the repository root until M2, where solver decoupling can be handled with focused
behavioral checks.

M0 includes:

- A root Rust workspace manifest.
- Minimal Rust crates for `annotation_schema`, `geometry_core`, and `render_core`.
- A `python/solver_pipeline` package stub for the future solver pipeline.
- A minimal README describing the v1 architecture and current status.
- `.gitignore` updates for Rust, Python, generated outputs, local environments, and
  private fixture conventions.
- An `examples/fixtures` layout note for future small reproducible fixtures.
- Roadmap updates marking completed bootstrap work and recording verification.

M0 excludes:

- Defining the actual `annotation.json` schema.
- Moving existing Python modules into `python/solver_pipeline`.
- Replacing Python drawing with JSON output.
- Implementing rendering, mask composition, GPUI, or solver execution from the GUI.
- Adding or changing license terms.

## Architecture

The workspace will use this initial layout:

```text
Cargo.toml
crates/
  annotation_schema/
  geometry_core/
  render_core/
python/
  solver_pipeline/
examples/
  fixtures/
```

`annotation_schema` is the future home for serde types that define the JSON boundary
between solver and renderer. In M0 it only needs a small public function and a unit
test so `cargo test --workspace` proves the crate is wired correctly.

`geometry_core` is the future home for pure Rust math kernels. It must not depend on
Python or PyO3 in M0.

`render_core` is the future headless renderer crate. It may depend on
`annotation_schema`, but it must not depend on GPUI or Python. In M0 it only proves
the crate boundary exists.

`python/solver_pipeline` is a package stub. It should import successfully,
but it should not claim to implement the solver pipeline yet.

## Data And Fixtures

The existing `example/` files stay in place. M0 will not delete or move them.

The new `examples/fixtures/` directory documents the preferred future fixture shape:
small, reproducible inputs and outputs that can support schema roundtrip tests,
renderer smoke tests, and later solver behavior checks. Large private local inputs
should be ignored by convention unless explicitly committed.

## Error Handling

M0 introduces no runtime workflow, so error handling is limited to avoiding misleading
entry points. Stub crates and packages should use clear names and tests rather
than stub commands that appear production-ready.

## Testing And Verification

The M0 implementation should run:

```bash
cargo metadata --format-version 1
cargo fmt --all -- --check
cargo test --workspace
python -c "import solver_pipeline; print(solver_pipeline.__version__)"
```

If Python import verification requires `PYTHONPATH=python`, that should be documented
in the verification notes.

## Roadmap Update

After implementation, `ROADMAP.md` should mark completed M0 items and keep M1 as the
next actionable milestone. If M0 finishes completely, the roadmap should clearly show
that annotation schema work is next.

## Commit Plan

The design spec is committed first as documentation. The M0 scaffold should be a
separate implementation commit after verification passes.
