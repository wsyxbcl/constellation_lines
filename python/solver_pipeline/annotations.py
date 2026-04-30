from dataclasses import dataclass, field
from typing import Any

from .annotation import SCHEMA_VERSION


@dataclass(frozen=True)
class ImageInfo:
    width_px: int
    height_px: int
    render_image_path: str | None = None


@dataclass(frozen=True)
class SourceGeometry:
    raw_path: str | None
    render_image_path: str | None
    raw_width_px: int | None = None
    raw_height_px: int | None = None


@dataclass(frozen=True)
class PlateSolution:
    center_ra_deg: float
    center_dec_deg: float
    roll_deg: float
    solver: str
    matched_star_count: int | None = None


@dataclass(frozen=True)
class ProjectionInfo:
    focal_length_mm: float
    k: float
    pixel_size_mm: float
    center_x_px: float
    center_y_px: float
    residual_correction_enabled: bool = False
    residual_correction_model: str = "none"


@dataclass(frozen=True)
class QualityInfo:
    status: str = "unknown"
    rms_before_tps_px: float | None = None
    rms_after_tps_px: float | None = None
    max_residual_px: float | None = None
    warnings: list[str] = field(default_factory=list)


@dataclass(frozen=True)
class SampledLine:
    id: str
    constellation: str | None
    from_catalog_id: str | None
    to_catalog_id: str | None
    points_px: list[dict[str, float]]
    visible: bool = True


@dataclass(frozen=True)
class SolverResult:
    image: ImageInfo
    source_geometry: SourceGeometry
    plate_solution: PlateSolution
    projection: ProjectionInfo
    constellation_lines: list[SampledLine]
    solver_messages: list[str] = field(default_factory=list)
    quality: QualityInfo = field(default_factory=QualityInfo)
    stars: dict[str, list[dict[str, Any]]] = field(
        default_factory=lambda: {"detected": [], "catalog": [], "matches": []}
    )
    residual_vectors: list[dict[str, Any]] = field(default_factory=list)
    tps_control_points: list[dict[str, Any]] = field(default_factory=list)


def build_annotation_document(result: SolverResult) -> dict[str, Any]:
    return {
        "schema_version": SCHEMA_VERSION,
        "metadata": {
            "created_by": "solver_pipeline",
            "created_at": None,
        },
        "image": {
            "width_px": result.image.width_px,
            "height_px": result.image.height_px,
            "coordinate_frame": "render_image_top_left_px",
            "render_image_path": result.image.render_image_path,
        },
        "source_geometry": {
            "raw_path": result.source_geometry.raw_path,
            "render_image_path": result.source_geometry.render_image_path,
            "assumption": "raw_and_render_image_same_geometry",
            "operations_forbidden": [
                "crop",
                "resize",
                "rotate",
                "perspective_correction",
                "lens_correction",
            ],
            "raw_width_px": result.source_geometry.raw_width_px,
            "raw_height_px": result.source_geometry.raw_height_px,
        },
        "plate_solution": {
            "center_ra_deg": result.plate_solution.center_ra_deg,
            "center_dec_deg": result.plate_solution.center_dec_deg,
            "roll_deg": result.plate_solution.roll_deg,
            "solver": result.plate_solution.solver,
            "matched_star_count": result.plate_solution.matched_star_count,
        },
        "projection": {
            "model": "ptgui_fisheye",
            "parameters": {
                "focal_length_mm": result.projection.focal_length_mm,
                "k": result.projection.k,
                "pixel_size_mm": result.projection.pixel_size_mm,
            },
            "center_px": {
                "x": result.projection.center_x_px,
                "y": result.projection.center_y_px,
            },
            "residual_correction": {
                "enabled": result.projection.residual_correction_enabled,
                "model": result.projection.residual_correction_model,
            },
        },
        "quality": {
            "status": result.quality.status,
            "rms_before_tps_px": result.quality.rms_before_tps_px,
            "rms_after_tps_px": result.quality.rms_after_tps_px,
            "max_residual_px": result.quality.max_residual_px,
            "warnings": list(result.quality.warnings),
        },
        "stars": {
            "detected": list(result.stars.get("detected", [])),
            "catalog": list(result.stars.get("catalog", [])),
            "matches": list(result.stars.get("matches", [])),
        },
        "constellations": {
            "lines": [_line_to_dict(line) for line in result.constellation_lines],
        },
        "diagnostics": {
            "residual_vectors": list(result.residual_vectors),
            "solver_messages": list(result.solver_messages),
            "tps_control_points": list(result.tps_control_points),
        },
    }


def _line_to_dict(line: SampledLine) -> dict[str, Any]:
    return {
        "id": line.id,
        "constellation": line.constellation,
        "from_catalog_id": line.from_catalog_id,
        "to_catalog_id": line.to_catalog_id,
        "points_px": line.points_px,
        "visible": line.visible,
    }
