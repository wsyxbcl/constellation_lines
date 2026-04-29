import sys

from solver_pipeline.cli import build_parser
from solver_pipeline.pipeline import SolverOptions, resolve_pixel_size_mm


def test_solve_parser_accepts_required_arguments_and_defaults():
    parser = build_parser()

    args = parser.parse_args(
        ["solve", "source.CR3", "render.jpg", "--output", "annotation.json"]
    )

    assert args.command == "solve"
    assert args.raw_path == "source.CR3"
    assert args.render_image_path == "render.jpg"
    assert args.output == "annotation.json"
    assert args.k == 1.0
    assert args.solve_size == 1000
    assert args.sensor == "full_frame"
    assert args.enable_tps is False
    assert args.tps_min_control_points == 12
    assert args.tps_max_control_residual_px == 150.0


def test_solve_parser_accepts_tps_flags():
    parser = build_parser()

    args = parser.parse_args(
        [
            "solve",
            "source.CR3",
            "render.jpg",
            "--output",
            "annotation.json",
            "--enable-tps",
            "--tps-min-control-points",
            "18",
            "--tps-max-control-residual-px",
            "80",
        ]
    )

    options = SolverOptions(
        raw_path=args.raw_path,
        render_image_path=args.render_image_path,
        output_path=args.output,
        enable_tps=args.enable_tps,
        tps_min_control_points=args.tps_min_control_points,
        tps_max_control_residual_px=args.tps_max_control_residual_px,
    )

    assert options.enable_tps is True
    assert options.tps_min_control_points == 18
    assert options.tps_max_control_residual_px == 80.0


def test_explicit_pixel_size_wins_over_sensor_heuristic():
    options = SolverOptions(
        raw_path="source.CR3",
        render_image_path="render.jpg",
        output_path="annotation.json",
        pixel_size_mm=0.01,
        sensor="apsc",
    )

    assert resolve_pixel_size_mm(options, raw_height_px=4000) == 0.01


def test_sensor_heuristic_applies_when_pixel_size_is_not_explicit():
    options = SolverOptions(
        raw_path="source.CR3",
        render_image_path="render.jpg",
        output_path="annotation.json",
        pixel_size_mm=None,
        sensor="apsc",
    )

    assert resolve_pixel_size_mm(options, raw_height_px=4000) == 24 / 4000 / 1.55


def test_cli_import_does_not_import_heavy_solve_dependencies():
    assert "rawpy" not in sys.modules
    assert "tetra3" not in sys.modules
    assert "scipy" not in sys.modules
