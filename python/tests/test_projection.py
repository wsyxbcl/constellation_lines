import numpy as np

from solver_pipeline.projection import ProjectionContext, sample_constellation_lines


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
    assert not messages


def test_sample_constellation_lines_skips_vertical_legacy_failure():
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
    assert "skipped constellation line 0" in messages[0]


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
    assert messages == []
