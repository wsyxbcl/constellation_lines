# M7 Render-Coordinate Star Matching Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Populate real render-coordinate matched-star residual data in `annotation.json`.

**Architecture:** Add pure Python star-matching helpers for crop-to-render mapping, centroid-order sanity, residual metrics, and annotation conversion. Wire those helpers into the Python solver pipeline through a small tetra3 catalog adapter while keeping tests free of RAW/tetra3 dependencies.

**Tech Stack:** Python dataclasses and pytest, existing `solver_pipeline` annotation schema helpers, existing Rust schema tests for compatibility.

---

### Task 1: Pure Star-Matching Helpers

**Files:**
- Create: `python/solver_pipeline/star_matching.py`
- Create: `python/tests/test_star_matching.py`

- [x] Add tests for crop centroid to render-pixel mapping at scale `1.0`.
- [x] Add tests for optional scaled render mapping.
- [x] Add tests for residual vectors, RMS, and max residual.
- [x] Add tests for centroid-order selection and ambiguity handling.
- [x] Add tests for missing catalog coordinate skips.
- [x] Add tests proving residual sanity failure disables TPS control counts.
- [x] Run `PYTHONPATH=python python -m pytest python/tests/test_star_matching.py` and confirm failures.
- [x] Implement the minimal helper module.
- [x] Re-run the test file and confirm it passes.

### Task 2: Annotation Output Wiring

**Files:**
- Modify: `python/solver_pipeline/annotations.py`
- Modify: `python/tests/test_solver_annotations.py`

- [x] Add `stars`, `residual_vectors`, and `tps_control_points` fields to `SolverResult` with empty defaults.
- [x] Write a test proving non-empty star/residual data is emitted into the existing schema keys.
- [x] Run the focused annotation test and confirm it fails.
- [x] Implement the annotation wiring without adding schema keys.
- [x] Re-run the focused test and confirm it passes.

### Task 3: Solver Pipeline Integration

**Files:**
- Modify: `python/solver_pipeline/pipeline.py`
- Modify: `python/tests/test_pipeline_tps.py`
- Modify: `ROADMAP.md`

- [x] Add a tetra3 catalog adapter that records adapter source and version diagnostics.
- [x] Add pure tests for pipeline-level diagnostics where feasible without importing tetra3/rawpy.
- [x] Wire matched centroids and catalog coordinates into the star-matching helpers.
- [x] Keep TPS disabled unless `--enable-tps` is set and residual sanity passes.
- [x] Run the real smoke script and inspect star/residual counts.
- [x] Record verification notes in `ROADMAP.md`.
- [x] Commit the implementation.
