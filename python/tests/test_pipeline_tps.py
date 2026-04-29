import sys

from solver_pipeline.pipeline import SolverOptions, append_tps_pipeline_diagnostics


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
