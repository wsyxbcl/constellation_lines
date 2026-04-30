from __future__ import annotations

from dataclasses import dataclass, field
import math
from statistics import median
from typing import Literal

from .projection import ProjectionContext, _legacy_rot_shift, _legacy_x_y

CentroidOrder = Literal["xy", "yx"]

MAX_MEDIAN_RESIDUAL_PX = 250.0
MAX_RMS_RESIDUAL_PX = 400.0
MAX_AMBIGUOUS_MEDIAN_RATIO = 1.2


@dataclass(frozen=True)
class CropMapping:
    solve_crop_origin_x: float
    solve_crop_origin_y: float
    solve_crop_width: int
    solve_crop_height: int
    raw_width_px: int
    raw_height_px: int
    render_width_px: int
    render_height_px: int

    @property
    def scale_x(self) -> float:
        return self.render_width_px / self.raw_width_px

    @property
    def scale_y(self) -> float:
        return self.render_height_px / self.raw_height_px


@dataclass(frozen=True)
class CatalogCoordinate:
    ra_deg: float
    dec_deg: float
    magnitude: float | None = None


@dataclass(frozen=True)
class MatchedStarInput:
    catalog_id: int | str
    centroid: tuple[float, float]
    catalog_coordinate: CatalogCoordinate | None
    brightness: float | None = None


@dataclass(frozen=True)
class ResidualSanityOptions:
    min_vectors: int = 6
    max_median_px: float = MAX_MEDIAN_RESIDUAL_PX
    max_rms_px: float = MAX_RMS_RESIDUAL_PX
    max_ambiguous_median_ratio: float = MAX_AMBIGUOUS_MEDIAN_RATIO


@dataclass(frozen=True)
class StarMatchingResult:
    detected: list[dict]
    catalog: list[dict]
    matches: list[dict]
    residual_vectors: list[dict]
    messages: list[str]
    rms_before_tps_px: float | None
    max_residual_px: float | None
    centroid_order: str
    residual_sanity_passed: bool
    tps_control_points: list[dict] = field(default_factory=list)
    tps_total_count: int = 0
    tps_usable_count: int = 0


@dataclass(frozen=True)
class _Candidate:
    order: str
    detected: list[dict]
    catalog: list[dict]
    matches: list[dict]
    residual_vectors: list[dict]
    residual_lengths: list[float]
    skipped_catalog_count: int

    @property
    def rms_px(self) -> float | None:
        if not self.residual_lengths:
            return None
        return math.sqrt(
            sum(value * value for value in self.residual_lengths)
            / len(self.residual_lengths)
        )

    @property
    def max_px(self) -> float | None:
        if not self.residual_lengths:
            return None
        return max(self.residual_lengths)

    @property
    def median_px(self) -> float | None:
        if not self.residual_lengths:
            return None
        return float(median(self.residual_lengths))


def map_crop_centroid_to_render_px(
    centroid: tuple[float, float],
    mapping: CropMapping,
    *,
    order: CentroidOrder,
) -> dict[str, float]:
    if mapping.raw_width_px <= 0 or mapping.raw_height_px <= 0:
        raise ValueError("raw dimensions must be greater than zero")
    if mapping.render_width_px <= 0 or mapping.render_height_px <= 0:
        raise ValueError("render dimensions must be greater than zero")
    first, second = float(centroid[0]), float(centroid[1])
    if order == "xy":
        centroid_x, centroid_y = first, second
    else:
        centroid_x, centroid_y = second, first
    return {
        "x": (mapping.solve_crop_origin_x + centroid_x) * mapping.scale_x,
        "y": (mapping.solve_crop_origin_y + centroid_y) * mapping.scale_y,
    }


def project_catalog_position_px(
    coordinate: CatalogCoordinate,
    context: ProjectionContext,
) -> dict[str, float]:
    x, y, _angular_separation = _legacy_x_y(
        context.center_ra_rad,
        context.center_dec_rad,
        math.radians(coordinate.ra_deg),
        math.radians(coordinate.dec_deg),
        context,
    )
    return _legacy_rot_shift(x, y, context)


def build_star_matching_result(
    *,
    matches: list[MatchedStarInput],
    mapping: CropMapping,
    projection_context: ProjectionContext,
    sanity_options: ResidualSanityOptions | None = None,
) -> StarMatchingResult:
    options = sanity_options or ResidualSanityOptions()
    candidates = [
        _build_candidate("xy", matches, mapping, projection_context),
        _build_candidate("yx", matches, mapping, projection_context),
    ]
    selected, status, reason = _select_candidate(candidates, options)
    sanity_passed = status == "passed"
    centroid_order = selected.order if sanity_passed else reason or selected.order
    if reason == "ambiguous_centroid_order":
        centroid_order = "ambiguous"

    messages = _mapping_messages(mapping)
    messages.extend(
        [
            f"star_matching: centroid_order={centroid_order}",
            _residual_sanity_message(status, selected, reason),
            "star_matching: matched_solver_count="
            f"{len(matches)} mapped_render_count={len(selected.matches)} "
            f"residual_vectors={len(selected.residual_vectors)}",
        ]
    )
    if selected.skipped_catalog_count:
        messages.append(
            f"star_matching: skipped_catalog_coordinate count={selected.skipped_catalog_count}"
        )

    tps_control_points = []
    if sanity_passed:
        tps_control_points = [
            {
                "catalog_id": vector["catalog_id"],
                "source_px": vector["from_px"],
                "target_px": vector["to_px"],
                "used": True,
            }
            for vector in selected.residual_vectors
        ]
    messages.append(
        "tps: control_points "
        f"total={len(selected.residual_vectors)} usable={len(tps_control_points)} "
        f"rejected_sanity={0 if sanity_passed else len(selected.residual_vectors)} "
        "rejected_outlier=0"
    )

    return StarMatchingResult(
        detected=selected.detected,
        catalog=selected.catalog,
        matches=selected.matches,
        residual_vectors=selected.residual_vectors,
        messages=messages,
        rms_before_tps_px=selected.rms_px,
        max_residual_px=selected.max_px,
        centroid_order=centroid_order,
        residual_sanity_passed=sanity_passed,
        tps_control_points=tps_control_points,
        tps_total_count=len(selected.residual_vectors),
        tps_usable_count=len(tps_control_points),
    )


def _build_candidate(
    order: CentroidOrder,
    inputs: list[MatchedStarInput],
    mapping: CropMapping,
    projection_context: ProjectionContext,
) -> _Candidate:
    detected = []
    catalog = []
    matches = []
    residual_vectors = []
    residual_lengths = []
    skipped_catalog_count = 0
    for index, match in enumerate(inputs):
        if match.catalog_coordinate is None:
            skipped_catalog_count += 1
            continue
        detected_id = f"detected-{index}"
        catalog_id = f"hip-{match.catalog_id}"
        detected_position = map_crop_centroid_to_render_px(
            match.centroid, mapping, order=order
        )
        projected_position = project_catalog_position_px(
            match.catalog_coordinate, projection_context
        )
        dx = detected_position["x"] - projected_position["x"]
        dy = detected_position["y"] - projected_position["y"]
        residual_length = math.hypot(dx, dy)
        if not all(
            math.isfinite(value)
            for value in (
                detected_position["x"],
                detected_position["y"],
                projected_position["x"],
                projected_position["y"],
                dx,
                dy,
                residual_length,
            )
        ):
            continue
        detected.append(
            {
                "id": detected_id,
                "position_px": detected_position,
                "brightness": match.brightness,
            }
        )
        catalog.append(
            {
                "id": catalog_id,
                "catalog": "hipparcos",
                "ra_deg": match.catalog_coordinate.ra_deg,
                "dec_deg": match.catalog_coordinate.dec_deg,
                "magnitude": match.catalog_coordinate.magnitude,
                "projected_position_px": projected_position,
            }
        )
        matches.append(
            {
                "detected_id": detected_id,
                "catalog_id": catalog_id,
                "used_for_fit": True,
                "residual_px": {"dx": dx, "dy": dy},
            }
        )
        residual_vectors.append(
            {
                "catalog_id": catalog_id,
                "from_px": projected_position,
                "to_px": detected_position,
                "used_for_fit": True,
            }
        )
        residual_lengths.append(residual_length)
    return _Candidate(
        order=order,
        detected=detected,
        catalog=catalog,
        matches=matches,
        residual_vectors=residual_vectors,
        residual_lengths=residual_lengths,
        skipped_catalog_count=skipped_catalog_count,
    )


def _select_candidate(
    candidates: list[_Candidate],
    options: ResidualSanityOptions,
) -> tuple[_Candidate, str, str | None]:
    ordered = sorted(
        candidates,
        key=lambda candidate: (
            math.inf if candidate.median_px is None else candidate.median_px
        ),
    )
    best = ordered[0]
    second = ordered[1]
    best_passes = _candidate_passes(best, options)
    second_passes = _candidate_passes(second, options)
    if not best_passes:
        return best, "failed", "residual_threshold"
    if second_passes and not _median_ratio_is_unambiguous(best, second, options):
        return best, "failed", "ambiguous_centroid_order"
    return best, "passed", None


def _candidate_passes(candidate: _Candidate, options: ResidualSanityOptions) -> bool:
    if len(candidate.residual_lengths) < options.min_vectors:
        return False
    median_px = candidate.median_px
    rms_px = candidate.rms_px
    if median_px is None or rms_px is None:
        return False
    return (
        math.isfinite(median_px)
        and math.isfinite(rms_px)
        and median_px <= options.max_median_px
        and rms_px <= options.max_rms_px
    )


def _median_ratio_is_unambiguous(
    best: _Candidate,
    second: _Candidate,
    options: ResidualSanityOptions,
) -> bool:
    best_median = best.median_px
    second_median = second.median_px
    if best_median is None or second_median is None:
        return False
    if best_median == 0:
        return math.isfinite(second_median) and second_median > 0
    return second_median / best_median >= options.max_ambiguous_median_ratio


def _residual_sanity_message(
    status: str,
    candidate: _Candidate,
    reason: str | None,
) -> str:
    message = (
        f"star_matching: residual_sanity status={status} "
        f"median_px={_format_optional_float(candidate.median_px)} "
        f"rms_px={_format_optional_float(candidate.rms_px)} "
        f"max_px={_format_optional_float(candidate.max_px)}"
    )
    if reason is not None:
        message += f" reason={reason}"
    return message


def _mapping_messages(mapping: CropMapping) -> list[str]:
    return [
        "star_matching: solver_input_size_px "
        f"width={mapping.solve_crop_width} height={mapping.solve_crop_height}",
        "star_matching: solve_crop_origin_px "
        f"x={mapping.solve_crop_origin_x} y={mapping.solve_crop_origin_y}",
        "star_matching: solve_crop_size_px "
        f"width={mapping.solve_crop_width} height={mapping.solve_crop_height}",
        "star_matching: render_image_size_px "
        f"width={mapping.render_width_px} height={mapping.render_height_px}",
        "star_matching: raw_image_size_px "
        f"width={mapping.raw_width_px} height={mapping.raw_height_px}",
        f"star_matching: render_scale x={mapping.scale_x} y={mapping.scale_y}",
    ]


def _format_optional_float(value: float | None) -> str:
    if value is None:
        return "none"
    return f"{value:.6g}"
