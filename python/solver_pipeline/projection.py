from dataclasses import dataclass
import math
from typing import Any, Callable

import numpy as np

from .annotations import SampledLine

MIN_LINE_LENGTH_EPS_PX = 1e-9
LEGACY_STAR_BREAK_GAP_PX = 20.0
# Applied to projected render-space x coordinate to preserve legacy output.
LEGACY_PROJECTED_X_OFFSET_PX = -16.0
# Applied to projected render-space y coordinate to preserve legacy output.
LEGACY_PROJECTED_Y_OFFSET_PX = -16.0


@dataclass(frozen=True)
class ProjectionContext:
    center_ra_rad: float
    center_dec_rad: float
    roll_rad: float
    focal_length_mm: float
    k: float
    pixel_size_mm: float
    raw_width_px: int
    raw_height_px: int


@dataclass(frozen=True)
class ShortenResult:
    points_px: list[dict[str, float]]
    skip_reason: str | None = None


class LineSamplingSkip(Exception):
    def __init__(self, reason: str, source: str = "line_sampling") -> None:
        super().__init__(reason)
        self.reason = reason
        self.source = source


def shorten_line_segment_px(
    p1: dict[str, float],
    p2: dict[str, float],
    break_gap_px: float,
) -> ShortenResult:
    x1 = float(p1["x"])
    y1 = float(p1["y"])
    x2 = float(p2["x"])
    y2 = float(p2["y"])
    if not all(math.isfinite(value) for value in (x1, y1, x2, y2)):
        return ShortenResult(points_px=[], skip_reason="non_finite_projected_point")

    dx = x2 - x1
    dy = y2 - y1
    length = math.hypot(dx, dy)
    if length <= MIN_LINE_LENGTH_EPS_PX:
        return ShortenResult(points_px=[], skip_reason="coincident_endpoints")
    if length <= 2 * break_gap_px:
        return ShortenResult(points_px=[], skip_reason="too_short_after_break_gap")

    unit_x = dx / length
    unit_y = dy / length
    return ShortenResult(
        points_px=[
            {"x": x1 + break_gap_px * unit_x, "y": y1 + break_gap_px * unit_y},
            {"x": x2 - break_gap_px * unit_x, "y": y2 - break_gap_px * unit_y},
        ],
    )


def sample_constellation_lines(
    cons_lines: np.ndarray,
    context: ProjectionContext,
    solver_messages: list[str],
    endpoint_warp: Callable[[dict[str, float]], dict[str, float]] | None = None,
) -> list[SampledLine]:
    sampled: list[SampledLine] = []
    solver_messages.append(
        f"line_sampling: legacy_projected_x_offset_px={LEGACY_PROJECTED_X_OFFSET_PX}"
    )
    solver_messages.append(
        f"line_sampling: legacy_projected_y_offset_px={LEGACY_PROJECTED_Y_OFFSET_PX}"
    )
    for index, line in enumerate(cons_lines):
        try:
            sampled_line = _sample_legacy_line(index, line, context, endpoint_warp)
        except LineSamplingSkip as skip:
            if skip.source == "tps":
                solver_messages.append(
                    f"tps: skipped_line line_index={index} reason={skip.reason}"
                )
            else:
                solver_messages.append(
                    f"line_sampling: skipped line_index={index} reason={skip.reason}"
                )
            continue
        except Exception as error:  # noqa: BLE001 - line-level isolation is intentional.
            solver_messages.append(
                "line_sampling: skipped "
                f"line_index={index} reason=projection_exception:{type(error).__name__}"
            )
            continue
        if len(sampled_line.points_px) < 2:
            solver_messages.append(
                f"line_sampling: skipped line_index={index} "
                "reason=fewer_than_two_usable_points"
            )
            continue
        sampled.append(sampled_line)
    return sampled


def _sample_legacy_line(
    index: int,
    line: Any,
    context: ProjectionContext,
    endpoint_warp: Callable[[dict[str, float]], dict[str, float]] | None,
) -> SampledLine:
    star_1 = line[0]
    star_2 = line[1]
    x1, y1, angular_separation_1 = _legacy_x_y(
        context.center_ra_rad,
        context.center_dec_rad,
        math.radians(float(star_1[0])),
        math.radians(float(star_1[1])),
        context,
    )
    x2, y2, angular_separation_2 = _legacy_x_y(
        context.center_ra_rad,
        context.center_dec_rad,
        math.radians(float(star_2[0])),
        math.radians(float(star_2[1])),
        context,
    )
    if not (
        angular_separation_1 < 0.4 * math.pi
        or angular_separation_2 < 0.4 * math.pi
    ):
        raise LineSamplingSkip("outside_visibility_threshold")

    point_1 = _legacy_rot_shift(x1, y1, context)
    point_2 = _legacy_rot_shift(x2, y2, context)
    if endpoint_warp is not None:
        point_1 = endpoint_warp(point_1)
        point_2 = endpoint_warp(point_2)
    shortened = shorten_line_segment_px(point_1, point_2, LEGACY_STAR_BREAK_GAP_PX)
    if shortened.skip_reason is not None:
        if (
            endpoint_warp is not None
            and shortened.skip_reason == "non_finite_projected_point"
        ):
            raise LineSamplingSkip("non_finite_corrected_point", source="tps")
        raise LineSamplingSkip(shortened.skip_reason)
    return SampledLine(
        id=f"legacy-line-{index}",
        constellation=None,
        from_catalog_id=None,
        to_catalog_id=None,
        points_px=shortened.points_px,
        visible=True,
    )


def _legacy_lens_radius(theta: float, context: ProjectionContext) -> float:
    # Adapted from legacy utils.py FishEyeImage.lens_func().
    # M2 preserves the PTGui k branches and angle convention for compatibility.
    if -1 <= context.k < 0:
        return context.focal_length_mm * math.sin(context.k * theta) / context.k
    if context.k == 0:
        return context.focal_length_mm * theta
    if 0 < context.k <= 1:
        return context.focal_length_mm * math.tan(context.k * theta) / context.k
    raise ValueError(f"unsupported legacy k value: {context.k}")


def _legacy_x_y(
    ra1_rad: float,
    dec1_rad: float,
    ra2_rad: float,
    dec2_rad: float,
    context: ProjectionContext,
) -> tuple[float, float, float]:
    # Adapted from legacy utils.py x_y().
    # Inputs and returned angular separation are radians.
    angular_separation = _angular_separation(ra1_rad, dec1_rad, ra2_rad, dec2_rad)
    angle = _position_angle(ra1_rad, dec1_rad, ra2_rad, dec2_rad)
    radius = _legacy_lens_radius(angular_separation, context) / context.pixel_size_mm
    return radius * math.cos(angle), radius * math.sin(angle), angular_separation


def _legacy_rot_shift(
    x: float,
    y: float,
    context: ProjectionContext,
) -> dict[str, float]:
    # Adapted from legacy utils.py FishEyeImage.rot_shift() and constellation().
    # M2 preserves sign conventions, RAW-centered coordinates, and the legacy -16 shift.
    rotated_once_x = -y
    rotated_once_y = x
    cos_roll = math.cos(context.roll_rad)
    sin_roll = math.sin(context.roll_rad)
    rolled_x = cos_roll * rotated_once_x - sin_roll * rotated_once_y
    rolled_y = sin_roll * rotated_once_x + cos_roll * rotated_once_y
    flipped_y = -rolled_y
    return {
        "x": rolled_x
        + (context.raw_width_px / 2)
        - 0.5
        + LEGACY_PROJECTED_X_OFFSET_PX,
        "y": flipped_y
        + (context.raw_height_px / 2)
        - 0.5
        + LEGACY_PROJECTED_Y_OFFSET_PX,
    }


def _angular_separation(ra1: float, dec1: float, ra2: float, dec2: float) -> float:
    sin_delta_dec = math.sin((dec2 - dec1) / 2)
    sin_delta_ra = math.sin((ra2 - ra1) / 2)
    a = (
        sin_delta_dec * sin_delta_dec
        + math.cos(dec1) * math.cos(dec2) * sin_delta_ra * sin_delta_ra
    )
    return 2 * math.atan2(math.sqrt(a), math.sqrt(max(0.0, 1 - a)))


def _position_angle(ra1: float, dec1: float, ra2: float, dec2: float) -> float:
    delta_ra = ra2 - ra1
    y = math.sin(delta_ra) * math.cos(dec2)
    x = math.cos(dec1) * math.sin(dec2) - math.sin(dec1) * math.cos(
        dec2
    ) * math.cos(delta_ra)
    return math.atan2(y, x)
