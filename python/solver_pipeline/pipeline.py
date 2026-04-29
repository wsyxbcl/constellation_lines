import json
import tempfile
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from .annotations import (
    ImageInfo,
    PlateSolution,
    ProjectionInfo,
    SolverResult,
    SourceGeometry,
    build_annotation_document,
)
from .projection import ProjectionContext, sample_constellation_lines


@dataclass(frozen=True)
class SolverOptions:
    raw_path: str
    render_image_path: str
    output_path: str
    focal_length_mm: float | None = None
    k: float = 1.0
    solve_size: int = 1000
    sensor: str = "full_frame"
    pixel_size_mm: float | None = None
    raw_iso_corr: bool = False
    constellation_lines_path: str | None = None
    enable_tps: bool = False
    tps_min_control_points: int = 12
    tps_max_control_residual_px: float = 150.0


def write_json_atomic(path: str | Path, annotation: dict[str, Any]) -> None:
    output_path = Path(path)
    output_path.parent.mkdir(parents=True, exist_ok=True)
    encoded = json.dumps(annotation, indent=2, ensure_ascii=False) + "\n"
    with tempfile.NamedTemporaryFile(
        "w",
        encoding="utf-8",
        dir=output_path.parent,
        prefix=f".{output_path.name}.",
        suffix=".tmp",
        delete=False,
    ) as file:
        temp_path = Path(file.name)
        file.write(encoded)
    temp_path.replace(output_path)


def resolve_pixel_size_mm(options: SolverOptions, raw_height_px: int) -> float:
    if options.pixel_size_mm is not None:
        return options.pixel_size_mm
    if options.sensor == "full_frame":
        return 24 / raw_height_px
    if options.sensor == "apsc":
        return 24 / raw_height_px / 1.55
    return 24 / raw_height_px


def append_tps_pipeline_diagnostics(
    options: SolverOptions,
    solver_messages: list[str],
) -> None:
    if not options.enable_tps:
        solver_messages.append("tps: disabled")
        return
    solver_messages.append("tps: skipped reason=no_render_coordinate_control_points")


def solve_to_annotation(options: SolverOptions) -> dict[str, Any]:
    # Heavy dependencies are intentionally imported lazily so default unit tests
    # and CLI imports do not require RAW/tetra3 runtime packages.
    import numpy as np
    from PIL import Image
    import rawpy
    import tetra3

    from .data_paths import default_constellation_lines_path

    raw_path = Path(options.raw_path)
    render_path = Path(options.render_image_path)
    if not raw_path.exists():
        raise FileNotFoundError(f"RAW input does not exist: {raw_path}")
    if not render_path.exists():
        raise FileNotFoundError(f"render image does not exist: {render_path}")

    with Image.open(render_path) as image:
        render_width_px, render_height_px = image.size

    with rawpy.imread(str(raw_path)) as raw_file:
        raw_rgb = raw_file.postprocess(
            gamma=(1, 1),
            no_auto_bright=True,
            output_bps=16,
        )
    raw_green = np.array(raw_rgb)[:, :, 1]
    raw_height_px, raw_width_px = raw_green.shape
    if options.raw_iso_corr:
        # Retained as an explicit option, but M2 avoids EXIF dependency here.
        raw_green = raw_green.copy()

    solve_size = options.solve_size
    ii = (raw_height_px - solve_size) // 2
    jj = (raw_width_px - solve_size) // 2
    solve_data = raw_green[ii : ii + solve_size, jj : jj + solve_size].astype(np.uint16)
    solve_data[solve_data <= 0] = 0
    solution = tetra3.Tetra3().solve_from_image(
        Image.fromarray(solve_data),
        distortion=[-0.5, 0],
        return_matches=True,
    )
    for key in ("RA", "Dec", "Roll"):
        if key not in solution:
            raise RuntimeError(f"tetra3 solution missing required key: {key}")

    focal_length_mm = options.focal_length_mm
    if focal_length_mm is None:
        raise RuntimeError(
            "automatic focal-length fallback requires unambiguous matched stars; "
            "pass --focal-length-mm for the M2 solve path"
        )

    pixel_size_mm = resolve_pixel_size_mm(options, raw_height_px)
    solver_messages = [
        "matched star coordinates omitted: solve crop coordinates are not render-image pixels"
    ]
    append_tps_pipeline_diagnostics(options, solver_messages)
    constellation_path = (
        Path(options.constellation_lines_path)
        if options.constellation_lines_path is not None
        else default_constellation_lines_path()
    )
    cons_lines = np.load(constellation_path)
    context = ProjectionContext(
        center_ra_rad=float(solution["RA"]) / 180 * np.pi,
        center_dec_rad=float(solution["Dec"]) / 180 * np.pi,
        roll_rad=float(solution["Roll"]) / 180 * np.pi,
        focal_length_mm=focal_length_mm,
        k=options.k,
        pixel_size_mm=pixel_size_mm,
        raw_width_px=raw_width_px,
        raw_height_px=raw_height_px,
    )
    sampled_lines = sample_constellation_lines(cons_lines, context, solver_messages)
    result = SolverResult(
        image=ImageInfo(
            width_px=render_width_px,
            height_px=render_height_px,
            render_image_path=str(render_path),
        ),
        source_geometry=SourceGeometry(
            raw_path=str(raw_path),
            render_image_path=str(render_path),
            raw_width_px=raw_width_px,
            raw_height_px=raw_height_px,
        ),
        plate_solution=PlateSolution(
            center_ra_deg=float(solution["RA"]),
            center_dec_deg=float(solution["Dec"]),
            roll_deg=float(solution["Roll"]),
            solver="tetra3",
            matched_star_count=_matched_star_count(solution),
        ),
        projection=ProjectionInfo(
            focal_length_mm=focal_length_mm,
            k=options.k,
            pixel_size_mm=pixel_size_mm,
            center_x_px=(render_width_px / 2) - 0.5,
            center_y_px=(render_height_px / 2) - 0.5,
        ),
        constellation_lines=sampled_lines,
        solver_messages=solver_messages,
    )
    return build_annotation_document(result)


def solve_and_write(options: SolverOptions) -> None:
    write_json_atomic(options.output_path, solve_to_annotation(options))


def _matched_star_count(solution: dict[str, Any]) -> int | None:
    matched = solution.get("matched_catID")
    if matched is None:
        return None
    return len(matched)
