# Agent Instructions

This file defines the operating rules for coding agents working on this repository.

## Mandatory Startup Behavior

Every time an agent is loaded or resumed:

1. Read `AGENTS.md`.
2. Read `ROADMAP.md`.
3. Inspect the current repository state before editing files.
4. Continue from the next actionable item in `ROADMAP.md`.

Bootstrap prompt:

> Read AGENTS.md and ROADMAP.md, then proceed.

## Project Intent

This project builds a single-image constellation annotation tool for wide-angle astrophotography.

The preferred v1 direction is:

- Keep the astronomy solving and calibration pipeline in Python for v1.
- Remove image drawing from the Python pipeline.
- Emit a stable `annotation.json` file as the boundary between solving and rendering.
- Implement rendering, overlay composition, mask handling, and the GPUI app in Rust.
- Use the GPUI app as an interactive editor for preview, mask editing, style tuning, diagnostics, and export.
- Only introduce PyO3/Rust acceleration for the solving backend after profiling proves a specific bottleneck.

The core product goal is not batch automation. The priority is a reliable single-image finishing workflow for photographers.

## Non-Negotiable Requirements

- Preserve the separation between solving and rendering.
- Do not bake rendering assumptions into the solver.
- Do not mutate the user's source RAW or edited JPEG files.
- Assume the RAW and edited JPEG share the same geometry only when the user explicitly provides a JPEG with no crop, rotation, resize, perspective correction, or lens correction.
- Keep `annotation.json` stable, versioned, and human-inspectable.
- Keep mask data separate from the source image.
- Keep the Rust renderer usable without the GPUI app.
- Avoid speculative PyO3 work until profiling data justifies it.
- Avoid speculative full-Rust astronomy solving in v1.
- Do not claim to have executed commands unless the execution is visible in the tool logs.

## Primary Operating Rules

1. Maintain `ROADMAP.md` continuously until the planned work is complete.
2. In `ROADMAP.md`, keep the three work sections: `Agent Work`, `User Work`, and `Future Work`.
3. Add implementation tracking items only under `Agent Work`.
4. Do not proactively add arbitrary items under `User Work`.
5. If `User Work` contains pending decisions that do not block the next technical step, proceed with reasonable defaults.
6. Ask the user only when a decision is destructive, irreversible, licensing-sensitive, or blocks further implementation.
7. When `Agent Work` is complete, promote the next actionable `Future Work` milestone into `Agent Work` as verifiable checklist items.
8. Keep patches small, coherent, and reviewable.
9. Refactor when necessary to keep the project maintainable.
10. Prefer completing a useful vertical slice over over-splitting work into tiny unfinished fragments.
11. Periodically compact completed roadmap items to keep `ROADMAP.md` readable.
12. Keep `Agent Work` and `Future Work` aligned with the implemented code.

## Architecture Principles

### Pipeline Boundary

The boundary between solving and rendering is `annotation.json`.

Python should produce:

- detected star coordinates;
- matched catalog stars;
- plate solution and projection parameters;
- residual diagnostics;
- optional TPS residual warp metadata;
- sampled constellation polylines in render-image pixel coordinates;
- quality metrics.

Rust should consume:

- edited JPEG or PNG input;
- `annotation.json`;
- optional sky/overlay mask;
- optional style configuration.

Rust should produce:

- annotated composite image;
- optional transparent overlay image;
- updated `annotation.json` when interactive edits change matches, masks, styles, or diagnostics;
- optional debug outputs such as residual tables or preview images.

### Python Backend

Python remains responsible for v1 astronomy and scientific-computing tasks:

- RAW loading and preprocessing;
- star detection;
- plate solving;
- catalog matching;
- global projection fitting;
- TPS residual correction;
- quality metric calculation.

Keep Python modules focused and testable. Do not reintroduce final image drawing into Python once the Rust renderer exists.

### Rust Workspace

Prefer a workspace layout similar to:

```text
crates/
  annotation_schema/   # serde data types for annotation.json and style files
  render_core/         # headless renderer, mask composition, export
  geometry_core/       # pure Rust math kernels, no PyO3 dependency
  app_gpui/            # GPUI app shell and interactive editor
python/
  solver_pipeline/     # Python astronomy pipeline
examples/
  fixtures/            # small reproducible test data
```

Keep the public API minimal and stable. Avoid coupling `render_core` to GPUI.

### Geometry and Coordinates

- Store all image-space coordinates in explicit pixel coordinates.
- Use top-left origin, positive x right, positive y down unless the schema states otherwise.
- Record render image width and height in `annotation.json`.
- Record any RAW crop, scaling, or orientation assumption explicitly.
- Use radians internally for spherical math unless a function name or schema field explicitly states otherwise.
- Do not mix RAW sensor coordinates, solver coordinates, preview coordinates, and render coordinates without named transforms.

### TPS and Calibration

- Treat TPS as a residual correction layer after a global projection model.
- Do not replace the global projection model with TPS alone.
- Implement outlier rejection before fitting TPS.
- Store residual metrics before and after TPS.
- Make control-point usage inspectable in debug data.
- Avoid trusting TPS extrapolation outside the control-point support region.

### Mask and Overlay

- Support a sky/visibility mask as a first-class artifact.
- The default mask meaning is: white shows overlay, black hides overlay.
- Feathering should be non-destructive and configurable.
- Mask editing must not alter the source JPEG.
- Composite export should be the primary photographer-facing output; transparent overlay export should remain available.

### GUI Principles

The GPUI app should prioritize single-image finishing:

- Open edited JPEG and `annotation.json`.
- Preview constellation overlay in real time.
- Toggle layers: detected stars, catalog stars, matches, residual vectors, constellation lines, labels, mask.
- Edit or import the sky mask.
- Tune style: line width, opacity, color, glow, label size, star dot size.
- Inspect and disable bad star matches.
- Recompute residual/TPS corrections when match usage changes.
- Export composite image and optional overlay.

Do not block v1 on a full terminal emulator or on full solver integration inside the GUI.

## Implementation Priorities

The agent should generally move in this order unless the codebase suggests a better sequence:

1. Establish repository/workspace scaffolding.
2. Define `annotation.json` schema and golden fixtures.
3. Split Python solving from Python drawing.
4. Generate `annotation.json` from the existing Python pipeline.
5. Build a headless Rust renderer that reads `annotation.json`.
6. Add mask-aware overlay composition.
7. Add a minimal GPUI viewer/editor.
8. Add interactive diagnostics: residual vectors and match toggles.
9. Add style controls and export settings.
10. Add profiling and only then consider Rust/PyO3 solver acceleration.

## Testing and Verification

Before each commit, run the checks that exist for the current repository state.

For Rust code, prefer:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

For Python code, prefer the available project commands. If no project tooling exists yet, add minimal tests before relying on unverified behavior.

Recommended Python checks once configured:

```bash
python -m pytest
python -m ruff check .
python -m ruff format --check .
```

For renderer behavior, keep golden image or geometry fixtures where practical:

- schema parse/roundtrip tests;
- polyline rendering smoke tests;
- mask alpha composition tests;
- geometry transform tests;
- residual/TPS metric tests.

Verification notes must include commands and expected outcomes.

## Git Behavior

- Work on the current branch unless the user or repository state clearly requires otherwise.
- Create commits when useful and coherent.
- Keep commit messages descriptive.
- Do not push to a remote unless explicitly requested.
- Do not rewrite published history unless explicitly requested.
- Do not delete user data, fixtures, or generated references without clear justification.

## Dependency Policy

- Prefer stable, well-maintained dependencies.
- Keep the astronomy/scientific stack in Python for v1 unless a Rust replacement materially reduces risk.
- Keep Rust rendering and schema crates free of Python dependencies.
- Pin unstable git dependencies when needed, especially GPUI/Zed revisions.
- Document dependency pinning decisions in `ROADMAP.md` or a dedicated notes file.

## Language Rules

- Repository Markdown documents should be written in English.
- Code, identifiers, comments, commit messages, and configuration should be written in English.
- User-facing UI may support English and Simplified Chinese once i18n is introduced.
- Discussion with the user may be in Simplified Chinese.

## Agent Reminder

When resuming work, start by reading:

- `AGENTS.md`
- `ROADMAP.md`

Then proceed with the next actionable task. Keep the first implementation vertical and useful: produce `annotation.json`, render it cleanly, and make the result editable for a single finished photograph.
