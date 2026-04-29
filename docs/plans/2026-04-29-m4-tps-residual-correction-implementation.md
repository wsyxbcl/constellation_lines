# M4 TPS Residual Correction Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add an optional TPS residual-correction path that can fit synthetic render-coordinate control points, expose diagnostics, and safely skip real solves that lack render-coordinate controls.

**Architecture:** Keep TPS in a focused Python module, keep projection line shortening pure, and integrate TPS through an optional endpoint warp before M3 vector shortening. The real solver path will default to TPS disabled and will emit a schema-valid global-only annotation with `tps: skipped reason=no_render_coordinate_control_points` when TPS is requested but current matched-star coordinates are ambiguous.

**Tech Stack:** Python dataclasses, NumPy, lazy SciPy `RBFInterpolator` for TPS fitting, pytest, existing Rust schema validation.

---

## Files

- Create: `python/solver_pipeline/tps.py`
  - Own TPS options, control-point filtering, lazy SciPy fitting, correction evaluation, diagnostics, and optional debug control-point records.
- Create: `python/tests/test_tps.py`
  - Cover non-finite filtering, residual outliers, insufficient controls, SciPy unavailable skip, synthetic RMS reduction, and two-point line endpoint correction before shortening.
- Modify: `python/solver_pipeline/projection.py`
  - Add optional endpoint warp before `shorten_line_segment_px()`.
  - Emit `tps: skipped_line ... reason=non_finite_corrected_point` if a TPS-corrected endpoint becomes non-finite.
- Modify: `python/tests/test_projection.py`
  - Cover endpoint warp order and TPS non-finite corrected endpoint diagnostics.
- Modify: `python/solver_pipeline/annotations.py`
  - Add optional quality/residual-correction/tps-control debug fields without changing required schema.
- Modify: `python/tests/test_solver_annotations.py`
  - Cover M1 shape with optional TPS quality/debug values.
- Modify: `python/solver_pipeline/pipeline.py`
  - Add `SolverOptions` TPS settings and real-solve skip diagnostics for missing render-coordinate controls.
- Modify: `python/solver_pipeline/cli.py`
  - Add `--enable-tps`, `--tps-min-control-points`, and `--tps-max-control-residual-px`.
- Modify: `python/tests/test_cli.py`
  - Cover CLI defaults and TPS flags without importing heavy solver dependencies.
- Modify: `ROADMAP.md`
  - Record M4 completion level and verification.

## Task 1: TPS Helper

- [x] **Step 1: Write failing TPS tests**

Add `python/tests/test_tps.py` with tests that import:

```python
from solver_pipeline.tps import (
    TpsControlPoint,
    TpsOptions,
    filter_control_points,
    fit_tps_correction,
)
```

Required assertions:

- non-finite control points increment `rejected_non_finite`;
- residuals above cutoff increment `rejected_outlier`;
- too few usable controls records `tps: skipped reason=insufficient_control_points usable=... required=...`;
- injected SciPy import failure records `tps: skipped reason=scipy_unavailable`;
- a synthetic residual field reduces RMS after TPS and produces finite corrected points.

- [x] **Step 2: Run TPS tests and confirm RED**

Run: `PYTHONPATH=python python -m pytest python/tests/test_tps.py -q`

Expected: import error because `solver_pipeline.tps` does not exist.

- [x] **Step 3: Implement `python/solver_pipeline/tps.py`**

Define:

```python
HARD_MIN_CONTROL_POINTS = 6
DEFAULT_MIN_CONTROL_POINTS = 12
DEFAULT_MAX_CONTROL_RESIDUAL_PX = 150.0

@dataclass(frozen=True)
class TpsOptions:
    enabled: bool = False
    min_control_points: int = DEFAULT_MIN_CONTROL_POINTS
    max_control_residual_px: float = DEFAULT_MAX_CONTROL_RESIDUAL_PX
    smoothing: float = 0.0

@dataclass(frozen=True)
class TpsControlPoint:
    id: str
    predicted_px: dict[str, float]
    observed_px: dict[str, float]
```

Implement deterministic filtering and lazy SciPy import only inside enabled fitting.

- [x] **Step 4: Run TPS tests and confirm GREEN**

Run: `PYTHONPATH=python python -m pytest python/tests/test_tps.py -q`

Expected: all TPS tests pass.

## Task 2: Projection Endpoint Warp

- [x] **Step 1: Write failing projection tests**

Update `python/tests/test_projection.py` to assert an endpoint warp runs before vector shortening. A test should pass a warp that shifts both projected endpoints by `+100` in x and confirm the final shortened points reflect the shifted endpoints before the 20px gap.

Add a second test where the warp returns `math.inf` for one coordinate and assert the line is skipped with:

```text
tps: skipped_line line_index=0 reason=non_finite_corrected_point
```

- [x] **Step 2: Run projection tests and confirm RED**

Run: `PYTHONPATH=python python -m pytest python/tests/test_projection.py -q`

Expected: fails because `sample_constellation_lines()` has no endpoint warp parameter.

- [x] **Step 3: Implement endpoint warp in projection**

Add an optional callable argument:

```python
endpoint_warp: Callable[[dict[str, float]], dict[str, float]] | None = None
```

Apply it after `_legacy_rot_shift()` and before `shorten_line_segment_px()`.

- [x] **Step 4: Run projection tests and confirm GREEN**

Run: `PYTHONPATH=python python -m pytest python/tests/test_projection.py -q`

Expected: all projection tests pass.

## Task 3: Annotation and CLI Integration

- [x] **Step 1: Write failing annotation/CLI tests**

Update tests to cover:

- `build_annotation_document()` can emit `quality.rms_before_tps_px`, `quality.rms_after_tps_px`, `quality.max_residual_px`, `projection.residual_correction.enabled=True`, and `diagnostics.tps_control_points`.
- CLI defaults keep TPS disabled with min controls 12 and residual cutoff 150.
- CLI flags populate `SolverOptions`.
- CLI import still does not import `rawpy`, `tetra3`, or `scipy`.

- [x] **Step 2: Run related tests and confirm RED**

Run:

```bash
PYTHONPATH=python python -m pytest python/tests/test_solver_annotations.py python/tests/test_cli.py -q
```

Expected: fails because dataclasses and parser do not yet expose TPS settings.

- [x] **Step 3: Implement dataclass/parser integration**

Add small optional dataclasses to `annotations.py` and fields to `SolverOptions`. Keep defaults equal to current M3 output.

- [x] **Step 4: Run related tests and confirm GREEN**

Run:

```bash
PYTHONPATH=python python -m pytest python/tests/test_solver_annotations.py python/tests/test_cli.py -q
```

Expected: all related tests pass.

## Task 4: Real Solver TPS Skip Path

- [x] **Step 1: Write failing pipeline test**

Add a test that monkeypatches the heavy solve dependencies and confirms `enable_tps=True` with current ambiguous match coordinates adds:

```text
tps: skipped reason=no_render_coordinate_control_points
```

to `diagnostics.solver_messages`, while `enable_tps=False` adds `tps: disabled`.

- [x] **Step 2: Run pipeline tests and confirm RED**

Run: `PYTHONPATH=python python -m pytest python -q`

Expected: fails because pipeline does not yet emit TPS diagnostics.

- [x] **Step 3: Implement skip path**

In `solve_to_annotation()`, keep real sample behavior global-only unless explicit render-coordinate control points exist. M4 current pipeline has no such controls, so:

- disabled: append `tps: disabled`;
- enabled: append `tps: skipped reason=no_render_coordinate_control_points`;
- do not import SciPy in either branch.

- [x] **Step 4: Run Python tests and confirm GREEN**

Run: `PYTHONPATH=python python -m pytest python -q`

Expected: all Python tests pass.

## Task 5: Verification, Roadmap, Commit

- [x] **Step 1: Run full verification**

Run:

```bash
PYTHONPATH=python python -m pytest python
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

- [x] **Step 2: Run optional M4 smoke**

Run:

```bash
PYTHONPATH=python py312/bin/python -m solver_pipeline solve example/022A7236.CR3 example/022A7236.jpg --focal-length-mm 20.5 --k 1 --enable-tps --output /tmp/constellation-lines-annotation-m4-tps.json
```

Expected for current real sample: schema-valid global-only output with `tps: skipped reason=no_render_coordinate_control_points`.

- [x] **Step 3: Update `ROADMAP.md`**

Record that M4 completed the TPS helper/path/diagnostics level. Only mark real sample TPS correction complete if smoke actually fits TPS.

- [x] **Step 4: Commit**

Run:

```bash
git add ROADMAP.md docs/plans/2026-04-29-m4-tps-residual-correction-implementation.md python/solver_pipeline python/tests
git commit -m "feat: add optional TPS residual path"
```
