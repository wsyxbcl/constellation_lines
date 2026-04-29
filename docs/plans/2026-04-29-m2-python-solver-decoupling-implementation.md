# M2 Python Solver Decoupling Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a new Python solver pipeline CLI that emits schema-compatible `annotation.json` without drawing final images.

**Architecture:** Use adapter-first modules under `python/solver_pipeline` while leaving legacy `utils.py` in place. Unit tests cover pure annotation assembly, safe JSON writing, CLI parsing, and line-sampling failure behavior without importing `rawpy`, `tetra3`, or using real RAW files. Heavy dependencies are imported lazily only in the real solve path.

**Tech Stack:** Python standard library, NumPy for line sampling arrays already used by the project, pytest, existing Rust schema tests for fixture validation.

---

## File Structure

- Create `python/solver_pipeline/__main__.py`: calls `cli.main()`.
- Create `python/solver_pipeline/cli.py`: argparse command parser and CLI entry point.
- Create `python/solver_pipeline/pipeline.py`: options dataclasses, lazy real solve path, atomic annotation write.
- Create `python/solver_pipeline/projection.py`: legacy projection helpers and line sampler with per-line warning handling.
- Create `python/solver_pipeline/annotations.py`: build M1-compatible annotation dictionaries from pipeline results.
- Create `python/solver_pipeline/data_paths.py`: resolve bundled `data/conslines.npy`.
- Modify `python/solver_pipeline/annotation.py`: keep M1 helper and add atomic JSON write helper if needed.
- Create or extend Python tests under `python/tests/`.
- Modify `README.md`: document the M2 CLI default `--k 1.0`, focal-length smoke path, and no-final-drawing behavior.
- Modify `ROADMAP.md`: mark M2 complete after implementation and verification.

## Task 1: Test Annotation Assembly And Atomic Write First

- [ ] **Step 1: Add failing tests in `python/tests/test_solver_annotations.py`**

Tests should assert that fake solver results produce:

- required M1 top-level keys;
- omitted `mask` and `style`;
- `projection.parameters` with typed `focal_length_mm`, `k`, `pixel_size_mm`;
- empty stars/matches when match coordinates are ambiguous;
- `diagnostics.solver_messages` explaining omitted match coordinates;
- output JSON is written through a temporary file replacement.

- [ ] **Step 2: Run tests**

Run: `PYTHONPATH=python python -m pytest python/tests/test_solver_annotations.py -q`

Expected: FAIL because `solver_pipeline.annotations` and the pipeline writer are missing.

## Task 2: Implement Annotation Assembly

- [ ] **Step 1: Add result dataclasses and builder in `annotations.py`**

Implement small dataclasses for image/source/solution/projection/line data and a function `build_annotation_document(result)` returning a dict.

- [ ] **Step 2: Add atomic JSON writer in `pipeline.py`**

Implement `write_json_atomic(path, annotation)` using a temp file in the destination directory and `Path.replace()`.

- [ ] **Step 3: Run annotation tests**

Run: `PYTHONPATH=python python -m pytest python/tests/test_solver_annotations.py -q`

Expected: PASS.

## Task 3: Test Legacy Line Sampling Behavior First

- [ ] **Step 1: Add failing tests in `python/tests/test_projection.py`**

Tests should assert:

- sampled line dictionaries always have at least two `points_px`;
- a vertical/invalid legacy line error is caught per line and reported in warnings;
- lines with fewer than two usable points are skipped;
- default diagnostics warnings mention skipped lines.

- [ ] **Step 2: Run tests**

Run: `PYTHONPATH=python python -m pytest python/tests/test_projection.py -q`

Expected: FAIL because `solver_pipeline.projection` is missing.

## Task 4: Implement Projection Adapter

- [ ] **Step 1: Add `projection.py`**

Copy/adapt small legacy helpers from `utils.py` with comments stating M2 preserves legacy angle/sign/coordinate behavior and the `-16` shift for M3 review.

- [ ] **Step 2: Implement line sampling with per-line failure isolation**

Implement sampler functions that skip invalid/too-short lines and append warning messages instead of raising for a single bad line.

- [ ] **Step 3: Run projection tests**

Run: `PYTHONPATH=python python -m pytest python/tests/test_projection.py -q`

Expected: PASS.

## Task 5: Test CLI Parsing And Lazy Imports First

- [ ] **Step 1: Add failing tests in `python/tests/test_cli.py`**

Tests should assert:

- parser accepts `solve RAW RENDER --output annotation.json`;
- default `k` is `1.0`;
- explicit `--pixel-size-mm` wins over sensor heuristic in options;
- importing `solver_pipeline.cli` does not import `rawpy` or `tetra3`.

- [ ] **Step 2: Run tests**

Run: `PYTHONPATH=python python -m pytest python/tests/test_cli.py -q`

Expected: FAIL because `solver_pipeline.cli` and options are missing.

## Task 6: Implement CLI And Lazy Solve Shell

- [ ] **Step 1: Add `cli.py` and `__main__.py`**

Implement argparse with the approved options and `main(argv=None)`.

- [ ] **Step 2: Add `pipeline.py` real solve shell**

Implement `solve_to_annotation(options)` with lazy imports inside the function. Keep heavy work behind this function so default tests do not require `rawpy` or `tetra3`.

- [ ] **Step 3: Run CLI tests**

Run: `PYTHONPATH=python python -m pytest python/tests/test_cli.py -q`

Expected: PASS.

## Task 7: Full Verification And Roadmap

- [ ] **Step 1: Update README and ROADMAP**

Document the new CLI, the M2 `--k 1.0` default caveat, focal-length smoke path, and verification results.

- [ ] **Step 2: Run full verification**

```bash
PYTHONPATH=python python -m pytest python
cargo test --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
```

Expected: all pass.

- [ ] **Step 3: Commit**

```bash
git add README.md ROADMAP.md python docs/plans/2026-04-29-m2-python-solver-decoupling-implementation.md
git commit -m "feat: add solver annotation pipeline"
```
