import argparse
import sys

from .pipeline import SolverOptions, solve_and_write


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(prog="solver_pipeline")
    subparsers = parser.add_subparsers(dest="command", required=True)
    solve = subparsers.add_parser("solve", help="solve an image pair to annotation.json")
    solve.add_argument("raw_path")
    solve.add_argument("render_image_path")
    solve.add_argument("--output", required=True)
    solve.add_argument("--focal-length-mm", type=float)
    solve.add_argument("--k", type=float, default=1.0)
    solve.add_argument("--solve-size", type=int, default=1000)
    solve.add_argument("--sensor", choices=("full_frame", "apsc"), default="full_frame")
    solve.add_argument("--pixel-size-mm", type=float)
    solve.add_argument("--raw-iso-corr", action="store_true")
    solve.add_argument("--constellation-lines")
    solve.add_argument("--enable-tps", action="store_true")
    solve.add_argument("--tps-min-control-points", type=int, default=12)
    solve.add_argument("--tps-max-control-residual-px", type=float, default=150.0)
    return parser


def options_from_args(args: argparse.Namespace) -> SolverOptions:
    return SolverOptions(
        raw_path=args.raw_path,
        render_image_path=args.render_image_path,
        output_path=args.output,
        focal_length_mm=args.focal_length_mm,
        k=args.k,
        solve_size=args.solve_size,
        sensor=args.sensor,
        pixel_size_mm=args.pixel_size_mm,
        raw_iso_corr=args.raw_iso_corr,
        constellation_lines_path=args.constellation_lines,
        enable_tps=args.enable_tps,
        tps_min_control_points=args.tps_min_control_points,
        tps_max_control_residual_px=args.tps_max_control_residual_px,
    )


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    if args.command == "solve":
        try:
            solve_and_write(options_from_args(args))
        except Exception as error:  # noqa: BLE001 - CLI boundary reports concise failures.
            print(f"solver_pipeline: {error}", file=sys.stderr)
            return 1
        return 0
    parser.error(f"unknown command: {args.command}")
    return 2
