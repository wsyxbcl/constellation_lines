from dataclasses import dataclass
import math
from typing import Any

import numpy as np

from .annotations import SampledLine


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


def sample_constellation_lines(
    cons_lines: np.ndarray,
    context: ProjectionContext,
    solver_messages: list[str],
) -> list[SampledLine]:
    sampled: list[SampledLine] = []
    for index, line in enumerate(cons_lines):
        try:
            sampled_line = _sample_legacy_line(index, line, context)
        except Exception as error:  # noqa: BLE001 - line-level isolation is intentional.
            solver_messages.append(f"skipped constellation line {index}: {error}")
            continue
        if len(sampled_line.points_px) < 2:
            solver_messages.append(
                f"skipped constellation line {index}: fewer than two usable points"
            )
            continue
        sampled.append(sampled_line)
    return sampled


def _sample_legacy_line(
    index: int,
    line: Any,
    context: ProjectionContext,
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
        return SampledLine(
            id=f"legacy-line-{index}",
            constellation=None,
            from_catalog_id=None,
            to_catalog_id=None,
            points_px=[],
            visible=False,
        )

    if x2 < x1:
        x1, x2 = x2, x1
        y1, y2 = y2, y1

    if x2 == x1:
        raise ZeroDivisionError("legacy slope calculation is vertical")

    # Adapted from legacy utils.py FishEyeImage.constellation().
    # M2 intentionally preserves the old slope-based shortening behavior.
    slope = (y2 - y1) / (x2 - x1)
    break_for_star = 20
    x1 += break_for_star * math.cos(math.atan(slope))
    y1 += break_for_star * math.sin(math.atan(slope))
    x2 -= break_for_star * math.cos(math.atan(slope))
    y2 -= break_for_star * math.sin(math.atan(slope))

    point_1 = _legacy_rot_shift(x1, y1, context)
    point_2 = _legacy_rot_shift(x2, y2, context)
    return SampledLine(
        id=f"legacy-line-{index}",
        constellation=None,
        from_catalog_id=None,
        to_catalog_id=None,
        points_px=[point_1, point_2],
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
    ra1: float,
    dec1: float,
    ra2: float,
    dec2: float,
    context: ProjectionContext,
) -> tuple[float, float, float]:
    # Adapted from legacy utils.py x_y().
    # M2 keeps the spherical math convention but avoids importing astropy in tests.
    angular_separation = _angular_separation(ra1, dec1, ra2, dec2)
    angle = _position_angle(ra1, dec1, ra2, dec2)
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
        "x": rolled_x + (context.raw_width_px / 2) - 0.5 - 16,
        "y": flipped_y + (context.raw_height_px / 2) - 0.5 - 16,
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
