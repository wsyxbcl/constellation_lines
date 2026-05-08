import sys
from types import SimpleNamespace

from solver_pipeline.pipeline import (
    SolverOptions,
    append_tps_pipeline_diagnostics,
    lookup_tetra3_catalog_coordinates,
    star_matching_quality,
    validate_tetra3_solution,
)


def test_tps_pipeline_diagnostics_records_disabled_without_importing_scipy():
    messages: list[str] = []
    options = SolverOptions(
        raw_path="source.CR3",
        render_image_path="render.jpg",
        output_path="annotation.json",
        enable_tps=False,
    )

    append_tps_pipeline_diagnostics(options, messages)

    assert messages == ["tps: disabled"]
    assert "scipy" not in sys.modules


def test_tps_pipeline_diagnostics_skips_when_render_controls_are_unavailable():
    messages: list[str] = []
    options = SolverOptions(
        raw_path="source.CR3",
        render_image_path="render.jpg",
        output_path="annotation.json",
        enable_tps=True,
    )

    append_tps_pipeline_diagnostics(options, messages)

    assert messages == ["tps: skipped reason=no_render_coordinate_control_points"]
    assert "scipy" not in sys.modules


def test_tetra3_catalog_adapter_records_source_and_version():
    messages: list[str] = []
    tetra3_module = SimpleNamespace(
        __version__="0.5.1",
        star_catalog_IDs=[11, 12],
        star_table=[(0.1, 0.2, 0, 0, 0, 3.0), (0.4, 0.5, 0, 0, 0, 6.0)],
    )

    coordinates = lookup_tetra3_catalog_coordinates(tetra3_module, [12, 99], messages)

    assert round(coordinates[12].ra_deg, 6) == 22.918312
    assert round(coordinates[12].dec_deg, 6) == 28.64789
    assert coordinates[12].magnitude == 6.0
    assert 99 not in coordinates
    assert (
        "star_matching: catalog_adapter "
        "source=tetra3.star_catalog_IDs+star_table tetra3_version=0.5.1"
    ) in messages
    assert "star_matching: skipped_catalog_coordinate count=1" in messages


def test_tetra3_catalog_adapter_records_unknown_version():
    messages: list[str] = []
    tetra3_module = SimpleNamespace(
        star_catalog_IDs=[11],
        star_table=[(0.1, 0.2)],
    )

    lookup_tetra3_catalog_coordinates(tetra3_module, [11], messages)

    assert (
        "star_matching: catalog_adapter "
        "source=tetra3.star_catalog_IDs+star_table tetra3_version=unknown"
    ) in messages


def test_star_matching_quality_records_tps_after_rms_when_fitted():
    star_matching = SimpleNamespace(
        residual_sanity_passed=True,
        rms_before_tps_px=26.0,
        max_residual_px=40.0,
    )
    tps_correction = SimpleNamespace(rms_after_px=0.5)

    quality = star_matching_quality(star_matching, tps_correction)

    assert quality.status == "ok"
    assert quality.rms_before_tps_px == 26.0
    assert quality.rms_after_tps_px == 0.5
    assert quality.max_residual_px == 40.0


def test_validate_tetra3_solution_reports_empty_solution_clearly():
    try:
        validate_tetra3_solution({"RA": None, "Dec": None, "Roll": None})
    except RuntimeError as error:
        assert "tetra3 did not find a valid plate solution" in str(error)
        assert "try a larger --solve-size" in str(error)
    else:
        raise AssertionError("expected empty tetra3 solution to fail")
