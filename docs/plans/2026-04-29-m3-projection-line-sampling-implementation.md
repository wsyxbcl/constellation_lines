# M3 Projection Line Sampling Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace legacy slope-based constellation line shortening with deterministic vector shortening while preserving annotation schema v0.1.

**Architecture:** M3 changes only Python projection and line sampling code. A pure `shorten_line_segment_px(p1, p2, break_gap_px) -> ShortenResult` handles geometry without diagnostics or constellation loading, while `sample_constellation_lines()` remains responsible for stable diagnostic messages and schema-valid sampled lines.

**Tech Stack:** Python 3.12-compatible standard library, NumPy test fixtures, existing `solver_pipeline` dataclasses, pytest, existing Rust schema checks.

---

## Files

- Modify: `python/solver_pipeline/projection.py`
  - Add explicit constants for minimum length, legacy star gap, and legacy projected offsets.
  - Add `ShortenResult` and `shorten_line_segment_px()`.
  - Replace slope-based shortening in `_sample_legacy_line()` with vector shortening.
  - Emit stable `line_sampling:` diagnostics from `sample_constellation_lines()`.
- Modify: `python/tests/test_projection.py`
  - Add pure unit tests for vertical, near-vertical, non-finite, coincident, too-short boundary, and deterministic shortening.
  - Update sampling tests for stable diagnostics.
- Modify: `ROADMAP.md`
  - Mark M3 completed after verification and record smoke skipped-reason statistics.

## Task 1: Pure Vector Shortening Tests

- [x] **Step 1: Write failing tests**

Add tests in `python/tests/test_projection.py`:

```python
def test_shorten_line_segment_px_handles_vertical_line():
    result = shorten_line_segment_px({"x": 10.0, "y": 0.0}, {"x": 10.0, "y": 100.0}, 20.0)
    assert result.skip_reason is None
    assert result.points_px == [{"x": 10.0, "y": 20.0}, {"x": 10.0, "y": 80.0}]


def test_shorten_line_segment_px_handles_near_vertical_line_without_non_finite_values():
    result = shorten_line_segment_px({"x": 10.0, "y": 0.0}, {"x": 10.000001, "y": 100.0}, 20.0)
    assert result.skip_reason is None
    assert all(math.isfinite(point[axis]) for point in result.points_px for axis in ("x", "y"))


def test_shorten_line_segment_px_skips_non_finite_before_length_math():
    result = shorten_line_segment_px({"x": math.nan, "y": 0.0}, {"x": 10.0, "y": 100.0}, 20.0)
    assert result.skip_reason == "non_finite_projected_point"
    assert result.points_px == []


def test_shorten_line_segment_px_skips_coincident_endpoints():
    result = shorten_line_segment_px({"x": 10.0, "y": 10.0}, {"x": 10.0, "y": 10.0}, 20.0)
    assert result.skip_reason == "coincident_endpoints"
    assert result.points_px == []


def test_shorten_line_segment_px_skips_too_short_boundary():
    assert shorten_line_segment_px({"x": 0.0, "y": 0.0}, {"x": 39.999, "y": 0.0}, 20.0).skip_reason == "too_short_after_break_gap"
    assert shorten_line_segment_px({"x": 0.0, "y": 0.0}, {"x": 40.0, "y": 0.0}, 20.0).skip_reason == "too_short_after_break_gap"
    result = shorten_line_segment_px({"x": 0.0, "y": 0.0}, {"x": 40.001, "y": 0.0}, 20.0)
    assert result.skip_reason is None
    assert result.points_px == [{"x": 20.0, "y": 0.0}, {"x": 20.001, "y": 0.0}]
```

- [x] **Step 2: Run tests and confirm RED**

Run: `PYTHONPATH=python python -m pytest python/tests/test_projection.py -q`

Expected: fails because `shorten_line_segment_px` and `ShortenResult` do not exist.

- [x] **Step 3: Implement pure shortening**

In `python/solver_pipeline/projection.py`, define:

```python
MIN_LINE_LENGTH_EPS_PX = 1e-9
LEGACY_STAR_BREAK_GAP_PX = 20.0
LEGACY_PROJECTED_X_OFFSET_PX = -16.0
LEGACY_PROJECTED_Y_OFFSET_PX = -16.0


@dataclass(frozen=True)
class ShortenResult:
    points_px: list[dict[str, float]]
    skip_reason: str | None = None
```

and implement finite checks before `math.hypot()`, epsilon coincident detection, `length <= 2 * break_gap_px` skip, and vector interpolation.

- [x] **Step 4: Run tests and confirm GREEN**

Run: `PYTHONPATH=python python -m pytest python/tests/test_projection.py -q`

Expected: pure shortening tests pass, sampling tests may still need diagnostic updates.

## Task 2: Sampling Diagnostics and Legacy Offset Naming

- [x] **Step 1: Write failing tests**

Update/add tests in `python/tests/test_projection.py` so `sample_constellation_lines()` records:

```text
line_sampling: legacy_projected_x_offset_px=-16.0
line_sampling: legacy_projected_y_offset_px=-16.0
line_sampling: skipped line_index=0 reason=coincident_endpoints
```

Also test that a visibility threshold skip records `reason=outside_visibility_threshold` and returns no invalid line.

- [x] **Step 2: Run tests and confirm RED**

Run: `PYTHONPATH=python python -m pytest python/tests/test_projection.py -q`

Expected: fails because diagnostics still use legacy prose and slope exceptions.

- [x] **Step 3: Implement sampling diagnostics**

Make `sample_constellation_lines()` append legacy offset metadata once per invocation and append stable skip messages:

```text
line_sampling: skipped line_index={index} reason={reason}
```

Keep line-level exception isolation with `reason=projection_exception:<ExceptionType>` only if an unexpected projection exception occurs.

- [x] **Step 4: Run tests and confirm GREEN**

Run: `PYTHONPATH=python python -m pytest python/tests/test_projection.py -q`

Expected: all projection tests pass.

## Task 3: Full Verification and Roadmap

- [x] **Step 1: Run Python and Rust checks**

Run:

```bash
PYTHONPATH=python python -m pytest python
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Expected: all pass.

- [x] **Step 2: Run M3 smoke and collect skipped reason stats**

Run:

```bash
PYTHONPATH=python py312/bin/python -m solver_pipeline solve example/022A7236.CR3 example/022A7236.jpg --focal-length-mm 20.5 --k 1 --output /tmp/constellation-lines-annotation-m3.json
```

Then count `diagnostics.solver_messages` messages matching `line_sampling: skipped ... reason=...`.

- [x] **Step 3: Update `ROADMAP.md`**

Record M3 verification commands and the smoke skipped reason counts. Keep M4/M5 follow-ups in `Future Work` only.

- [x] **Step 4: Commit**

Run:

```bash
git add ROADMAP.md docs/plans/2026-04-29-m3-projection-line-sampling-implementation.md python/solver_pipeline/projection.py python/tests/test_projection.py
git commit -m "feat: clean up projection line sampling"
```
