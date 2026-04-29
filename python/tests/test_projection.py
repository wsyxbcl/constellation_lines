import math

import numpy as np
import pytest

from solver_pipeline.projection import (
    ProjectionContext,
    sample_constellation_lines,
    shorten_line_segment_px,
)


def test_shorten_line_segment_px_handles_vertical_line():
    result = shorten_line_segment_px(
        {"x": 10.0, "y": 0.0},
        {"x": 10.0, "y": 100.0},
        20.0,
    )

    assert result.skip_reason is None
    assert result.points_px == [{"x": 10.0, "y": 20.0}, {"x": 10.0, "y": 80.0}]


def test_shorten_line_segment_px_handles_near_vertical_line_without_non_finite_values():
    result = shorten_line_segment_px(
        {"x": 10.0, "y": 0.0},
        {"x": 10.000001, "y": 100.0},
        20.0,
    )

    assert result.skip_reason is None
    assert all(
        math.isfinite(point[axis])
        for point in result.points_px
        for axis in ("x", "y")
    )


def test_shorten_line_segment_px_skips_non_finite_before_length_math():
    result = shorten_line_segment_px(
        {"x": math.nan, "y": 0.0},
        {"x": 10.0, "y": 100.0},
        20.0,
    )

    assert result.skip_reason == "non_finite_projected_point"
    assert result.points_px == []


def test_shorten_line_segment_px_skips_coincident_endpoints():
    result = shorten_line_segment_px(
        {"x": 10.0, "y": 10.0},
        {"x": 10.0, "y": 10.0},
        20.0,
    )

    assert result.skip_reason == "coincident_endpoints"
    assert result.points_px == []


def test_shorten_line_segment_px_skips_too_short_boundary():
    assert (
        shorten_line_segment_px(
            {"x": 0.0, "y": 0.0},
            {"x": 39.999, "y": 0.0},
            20.0,
        ).skip_reason
        == "too_short_after_break_gap"
    )
    assert (
        shorten_line_segment_px(
            {"x": 0.0, "y": 0.0},
            {"x": 40.0, "y": 0.0},
            20.0,
        ).skip_reason
        == "too_short_after_break_gap"
    )

    result = shorten_line_segment_px(
        {"x": 0.0, "y": 0.0},
        {"x": 40.001, "y": 0.0},
        20.0,
    )

    assert result.skip_reason is None
    assert result.points_px[0] == {"x": 20.0, "y": 0.0}
    assert result.points_px[1]["x"] == pytest.approx(20.001)
    assert result.points_px[1]["y"] == 0.0


def test_shorten_line_segment_px_is_deterministic():
    p1 = {"x": 1.25, "y": 8.5}
    p2 = {"x": 101.25, "y": 208.5}

    first = shorten_line_segment_px(p1, p2, 20.0)
    second = shorten_line_segment_px(p1, p2, 20.0)

    assert first == second


def test_sample_constellation_lines_emits_schema_valid_points():
    context = ProjectionContext(
        center_ra_rad=0.0,
        center_dec_rad=0.0,
        roll_rad=0.0,
        focal_length_mm=20.5,
        k=1.0,
        pixel_size_mm=0.006,
        raw_width_px=1000,
        raw_height_px=667,
    )
    cons_lines = np.array([[[1.0, 0.0], [2.0, 0.5]]])
    messages: list[str] = []

    lines = sample_constellation_lines(cons_lines, context, messages)

    assert len(lines) == 1
    assert len(lines[0].points_px) == 2
    assert messages == [
        "line_sampling: legacy_projected_x_offset_px=-16.0",
        "line_sampling: legacy_projected_y_offset_px=-16.0",
    ]


def test_sample_constellation_lines_applies_endpoint_warp_before_shortening():
    context = ProjectionContext(
        center_ra_rad=0.0,
        center_dec_rad=0.0,
        roll_rad=0.0,
        focal_length_mm=20.5,
        k=1.0,
        pixel_size_mm=0.006,
        raw_width_px=1000,
        raw_height_px=667,
    )
    cons_lines = np.array([[[1.0, 0.0], [2.0, 0.5]]])
    messages_without_warp: list[str] = []
    messages_with_warp: list[str] = []

    lines_without_warp = sample_constellation_lines(
        cons_lines,
        context,
        messages_without_warp,
    )
    lines_with_warp = sample_constellation_lines(
        cons_lines,
        context,
        messages_with_warp,
        endpoint_warp=lambda point: {"x": point["x"] + 100.0, "y": point["y"]},
    )

    assert len(lines_with_warp) == 1
    for warped_point, original_point in zip(
        lines_with_warp[0].points_px,
        lines_without_warp[0].points_px,
        strict=True,
    ):
        assert warped_point["x"] == pytest.approx(original_point["x"] + 100.0)
        assert warped_point["y"] == pytest.approx(original_point["y"])


def test_sample_constellation_lines_skips_non_finite_tps_corrected_endpoint():
    context = ProjectionContext(
        center_ra_rad=0.0,
        center_dec_rad=0.0,
        roll_rad=0.0,
        focal_length_mm=20.5,
        k=1.0,
        pixel_size_mm=0.006,
        raw_width_px=1000,
        raw_height_px=667,
    )
    cons_lines = np.array([[[1.0, 0.0], [2.0, 0.5]]])
    messages: list[str] = []

    lines = sample_constellation_lines(
        cons_lines,
        context,
        messages,
        endpoint_warp=lambda point: {"x": math.inf, "y": point["y"]},
    )

    assert lines == []
    assert messages[-1] == (
        "tps: skipped_line line_index=0 reason=non_finite_corrected_point"
    )


def test_sample_constellation_lines_skips_coincident_endpoints_with_reason():
    context = ProjectionContext(
        center_ra_rad=0.0,
        center_dec_rad=0.0,
        roll_rad=0.0,
        focal_length_mm=20.5,
        k=1.0,
        pixel_size_mm=0.006,
        raw_width_px=1000,
        raw_height_px=667,
    )
    cons_lines = np.array([[[1.0, 0.0], [1.0, 0.0]]])
    messages: list[str] = []

    lines = sample_constellation_lines(cons_lines, context, messages)

    assert lines == []
    assert messages == [
        "line_sampling: legacy_projected_x_offset_px=-16.0",
        "line_sampling: legacy_projected_y_offset_px=-16.0",
        "line_sampling: skipped line_index=0 reason=coincident_endpoints",
    ]


def test_sample_constellation_lines_skips_visibility_threshold_with_reason():
    context = ProjectionContext(
        center_ra_rad=0.0,
        center_dec_rad=0.0,
        roll_rad=0.0,
        focal_length_mm=20.5,
        k=1.0,
        pixel_size_mm=0.006,
        raw_width_px=1000,
        raw_height_px=667,
    )
    cons_lines = np.array([[[180.0, 0.0], [181.0, 0.0]]])
    messages: list[str] = []

    lines = sample_constellation_lines(cons_lines, context, messages)

    assert lines == []
    assert messages == [
        "line_sampling: legacy_projected_x_offset_px=-16.0",
        "line_sampling: legacy_projected_y_offset_px=-16.0",
        "line_sampling: skipped line_index=0 reason=outside_visibility_threshold",
    ]


def test_sample_constellation_lines_skips_lines_with_fewer_than_two_points():
    context = ProjectionContext(
        center_ra_rad=0.0,
        center_dec_rad=0.0,
        roll_rad=0.0,
        focal_length_mm=20.5,
        k=1.0,
        pixel_size_mm=0.006,
        raw_width_px=1000,
        raw_height_px=667,
    )
    messages: list[str] = []

    lines = sample_constellation_lines(np.empty((0, 2, 2)), context, messages)

    assert lines == []
    assert messages == [
        "line_sampling: legacy_projected_x_offset_px=-16.0",
        "line_sampling: legacy_projected_y_offset_px=-16.0",
    ]
