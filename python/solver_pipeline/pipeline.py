import json
import math
import tempfile
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from .annotations import (
    ImageInfo,
    PlateSolution,
    ProjectionInfo,
    QualityInfo,
    SolverResult,
    SourceGeometry,
    build_annotation_document,
)
from .projection import ProjectionContext, sample_constellation_lines
from .star_matching import (
    CatalogCoordinate,
    CropMapping,
    MatchedStarInput,
    build_star_matching_result,
)
from .tps import TpsControlPoint, TpsOptions, fit_tps_correction

TIFF_SOLVER_EXTENSIONS = {".tif", ".tiff"}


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


def is_tiff_solver_input(path: str | Path) -> bool:
    return Path(path).suffix.lower() in TIFF_SOLVER_EXTENSIONS


def load_solver_luminance_image(path: str | Path) -> tuple[Any, int, int, str]:
    """Load the solver luminance plane from RAW or linear TIFF input."""
    import numpy as np

    input_path = Path(path)
    if is_tiff_solver_input(input_path):
        from PIL import Image

        with Image.open(input_path) as image:
            pixels = np.array(image)
        if pixels.ndim == 2:
            luminance = pixels
        elif pixels.ndim == 3 and pixels.shape[2] >= 2:
            # Keep the existing RAW path convention: solve on the green channel.
            luminance = pixels[:, :, 1]
        elif pixels.ndim == 3 and pixels.shape[2] == 1:
            luminance = pixels[:, :, 0]
        else:
            raise ValueError(f"unsupported TIFF solver image shape: {pixels.shape}")
        plane = _to_solver_uint16(luminance, np)
        height_px, width_px = plane.shape
        return plane, width_px, height_px, "tiff_linear"

    import rawpy

    with rawpy.imread(str(input_path)) as raw_file:
        raw_rgb = raw_file.postprocess(
            gamma=(1, 1),
            no_auto_bright=True,
            output_bps=16,
        )
    raw_green = np.array(raw_rgb)[:, :, 1]
    height_px, width_px = raw_green.shape
    return raw_green, width_px, height_px, "rawpy_postprocess"


def _to_solver_uint16(values: Any, np: Any) -> Any:
    array = np.asarray(values)
    if array.dtype == np.uint16:
        return array
    if np.issubdtype(array.dtype, np.floating):
        finite = np.nan_to_num(array, nan=0.0, posinf=0.0, neginf=0.0)
        max_value = float(finite.max()) if finite.size else 0.0
        if max_value <= 1.0:
            finite = finite * 65535.0
        return np.clip(finite, 0.0, 65535.0).astype(np.uint16)
    if np.issubdtype(array.dtype, np.integer):
        info = np.iinfo(array.dtype)
        clipped = np.clip(array, 0, info.max).astype(np.float64)
        if info.max != 65535:
            clipped *= 65535.0 / float(info.max)
        return np.clip(clipped, 0.0, 65535.0).astype(np.uint16)
    return np.asarray(array, dtype=np.uint16)


def append_tps_pipeline_diagnostics(
    options: SolverOptions,
    solver_messages: list[str],
) -> None:
    if not options.enable_tps:
        solver_messages.append("tps: disabled")
        return
    solver_messages.append("tps: skipped reason=no_render_coordinate_control_points")


def lookup_tetra3_catalog_coordinates(
    tetra3_module: Any,
    catalog_ids: list[int],
    solver_messages: list[str],
) -> dict[int, CatalogCoordinate]:
    version = getattr(tetra3_module, "__version__", "unknown")
    solver_messages.append(
        "star_matching: catalog_adapter "
        "source=tetra3.star_catalog_IDs+star_table "
        f"tetra3_version={version}"
    )
    try:
        catalog_id_values = list(getattr(tetra3_module, "star_catalog_IDs"))
        star_table = list(getattr(tetra3_module, "star_table"))
    except Exception:  # noqa: BLE001 - adapter failures become diagnostics.
        solver_messages.append(
            f"star_matching: skipped_catalog_coordinate count={len(catalog_ids)}"
        )
        return {}

    index_by_id = {
        int(catalog_id): index for index, catalog_id in enumerate(catalog_id_values)
    }
    coordinates: dict[int, CatalogCoordinate] = {}
    skipped = 0
    for catalog_id in catalog_ids:
        index = index_by_id.get(int(catalog_id))
        if index is None or index >= len(star_table):
            skipped += 1
            continue
        row = star_table[index]
        if len(row) < 2:
            skipped += 1
            continue
        magnitude = float(row[5]) if len(row) >= 6 else None
        coordinates[int(catalog_id)] = CatalogCoordinate(
            ra_deg=math.degrees(float(row[0])),
            dec_deg=math.degrees(float(row[1])),
            magnitude=magnitude,
        )
    if skipped:
        solver_messages.append(f"star_matching: skipped_catalog_coordinate count={skipped}")
    return coordinates


def solve_to_annotation(options: SolverOptions) -> dict[str, Any]:
    # Heavy dependencies are intentionally imported lazily so default unit tests
    # and CLI imports do not require RAW/tetra3 runtime packages.
    import numpy as np
    from PIL import Image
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

    raw_green, raw_width_px, raw_height_px, solver_input_kind = (
        load_solver_luminance_image(raw_path)
    )
    if options.raw_iso_corr:
        # Retained as an explicit option, but M2 avoids EXIF dependency here.
        raw_green = raw_green.copy()

    solve_size = options.solve_size
    ii = (raw_height_px - solve_size) // 2
    jj = (raw_width_px - solve_size) // 2
    solve_data = raw_green[ii : ii + solve_size, jj : jj + solve_size].astype(np.uint16)
    solve_data[solve_data <= 0] = 0
    tetra3_solver = tetra3.Tetra3()
    solution = tetra3_solver.solve_from_image(
        Image.fromarray(solve_data),
        distortion=[-0.5, 0],
        return_matches=True,
    )
    validate_tetra3_solution(solution)

    focal_length_mm = options.focal_length_mm
    if focal_length_mm is None:
        raise RuntimeError(
            "automatic focal-length fallback requires unambiguous matched stars; "
            "pass --focal-length-mm for the M2 solve path"
        )

    pixel_size_mm = resolve_pixel_size_mm(options, raw_height_px)
    solver_messages: list[str] = []
    solver_messages.append(
        "solver_input: "
        f"type={solver_input_kind} width={raw_width_px} height={raw_height_px}"
    )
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
    star_matching = _build_star_matching_from_solution(
        solution=solution,
        tetra3_module=tetra3_solver,
        mapping=CropMapping(
            solve_crop_origin_x=jj,
            solve_crop_origin_y=ii,
            solve_crop_width=solve_size,
            solve_crop_height=solve_size,
            raw_width_px=raw_width_px,
            raw_height_px=raw_height_px,
            render_width_px=render_width_px,
            render_height_px=render_height_px,
        ),
        projection_context=context,
        solver_messages=solver_messages,
    )
    tps_correction = None
    if star_matching is None:
        append_tps_pipeline_diagnostics(options, solver_messages)
    elif not options.enable_tps:
        solver_messages.append("tps: disabled")
    elif not star_matching.residual_sanity_passed:
        solver_messages.append("tps: skipped reason=star_match_residual_sanity_failed")
    else:
        control_points = [
            TpsControlPoint(
                id=str(point["catalog_id"]),
                predicted_px=point["source_px"],
                observed_px=point["target_px"],
            )
            for point in star_matching.tps_control_points
        ]
        tps_correction = fit_tps_correction(
            control_points,
            TpsOptions(
                enabled=True,
                min_control_points=options.tps_min_control_points,
                max_control_residual_px=options.tps_max_control_residual_px,
            ),
            solver_messages,
        )
    endpoint_warp = (
        tps_correction.correct_point_px if tps_correction is not None else None
    )
    sampled_lines = sample_constellation_lines(
        cons_lines, context, solver_messages, endpoint_warp=endpoint_warp
    )
    quality = (
        star_matching_quality(star_matching, tps_correction)
        if star_matching is not None
        else None
    )
    tps_control_points = (
        tps_correction.debug_control_points()
        if tps_correction is not None
        else (star_matching.tps_control_points if star_matching is not None else [])
    )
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
            residual_correction_enabled=tps_correction is not None,
            residual_correction_model=(
                "thin_plate_spline" if tps_correction is not None else "none"
            ),
        ),
        constellation_lines=sampled_lines,
        solver_messages=solver_messages,
        quality=quality if quality is not None else QualityInfo(),
        stars={
            "detected": star_matching.detected if star_matching is not None else [],
            "catalog": star_matching.catalog if star_matching is not None else [],
            "matches": star_matching.matches if star_matching is not None else [],
        },
        residual_vectors=(
            star_matching.residual_vectors if star_matching is not None else []
        ),
        tps_control_points=tps_control_points,
    )
    return build_annotation_document(result)


def solve_and_write(options: SolverOptions) -> None:
    write_json_atomic(options.output_path, solve_to_annotation(options))


def _matched_star_count(solution: dict[str, Any]) -> int | None:
    matched = solution.get("matched_catID")
    if matched is None:
        return None
    return len(matched)


def validate_tetra3_solution(solution: dict[str, Any]) -> None:
    missing = [key for key in ("RA", "Dec", "Roll") if solution.get(key) is None]
    if missing:
        raise RuntimeError(
            "tetra3 did not find a valid plate solution "
            f"(missing {', '.join(missing)}); try a larger --solve-size"
        )


def _build_star_matching_from_solution(
    *,
    solution: dict[str, Any],
    tetra3_module: Any,
    mapping: CropMapping,
    projection_context: ProjectionContext,
    solver_messages: list[str],
):
    matched_centroids = solution.get("matched_centroids")
    matched_catalog_ids = solution.get("matched_catID")
    if matched_centroids is None or matched_catalog_ids is None:
        solver_messages.append("star_matching: skipped reason=missing_solver_matches")
        return None
    catalog_ids = [int(catalog_id) for catalog_id in matched_catalog_ids]
    catalog_coordinates = lookup_tetra3_catalog_coordinates(
        tetra3_module, catalog_ids, solver_messages
    )
    inputs = [
        MatchedStarInput(
            catalog_id=catalog_id,
            centroid=(float(centroid[0]), float(centroid[1])),
            catalog_coordinate=catalog_coordinates.get(catalog_id),
        )
        for catalog_id, centroid in zip(catalog_ids, matched_centroids, strict=False)
    ]
    result = build_star_matching_result(
        matches=inputs,
        mapping=mapping,
        projection_context=projection_context,
    )
    solver_messages.extend(result.messages)
    return result


def star_matching_quality(star_matching, tps_correction: Any | None = None) -> Any:
    return QualityInfo(
        status="ok" if star_matching.residual_sanity_passed else "warning",
        rms_before_tps_px=star_matching.rms_before_tps_px,
        rms_after_tps_px=(
            tps_correction.rms_after_px if tps_correction is not None else None
        ),
        max_residual_px=star_matching.max_residual_px,
    )
