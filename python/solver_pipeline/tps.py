from collections.abc import Callable
from dataclasses import dataclass
import math
from typing import Any

import numpy as np

HARD_MIN_CONTROL_POINTS = 6
DEFAULT_MIN_CONTROL_POINTS = 12
DEFAULT_MAX_CONTROL_RESIDUAL_PX = 150.0


@dataclass(frozen=True)
class TpsOptions:
    enabled: bool = False
    min_control_points: int = DEFAULT_MIN_CONTROL_POINTS
    max_control_residual_px: float = DEFAULT_MAX_CONTROL_RESIDUAL_PX
    smoothing: float = 0.0

    def __post_init__(self) -> None:
        if self.min_control_points < HARD_MIN_CONTROL_POINTS:
            raise ValueError(
                "min_control_points must be at least "
                f"{HARD_MIN_CONTROL_POINTS}, got {self.min_control_points}"
            )


@dataclass(frozen=True)
class TpsControlPoint:
    id: str
    predicted_px: dict[str, float]
    observed_px: dict[str, float]


@dataclass(frozen=True)
class FilteredControlPoints:
    total: int
    usable: list[TpsControlPoint]
    rejected_non_finite: int
    rejected_outlier: int


@dataclass(frozen=True)
class TpsCorrection:
    interpolator: Any
    control_points: list[TpsControlPoint]
    rms_before_px: float
    rms_after_px: float
    max_residual_px: float

    def correct_point_px(self, point_px: dict[str, float]) -> dict[str, float]:
        x = float(point_px["x"])
        y = float(point_px["y"])
        residual = self.interpolator(np.array([[x, y]], dtype=float))[0]
        return {"x": x + float(residual[0]), "y": y + float(residual[1])}

    def debug_control_points(self) -> list[dict[str, Any]]:
        return [
            {
                "id": point.id,
                "predicted_px": point.predicted_px,
                "observed_px": point.observed_px,
                "used_for_tps": True,
            }
            for point in self.control_points
        ]


def filter_control_points(
    control_points: list[TpsControlPoint],
    options: TpsOptions,
) -> FilteredControlPoints:
    usable: list[TpsControlPoint] = []
    rejected_non_finite = 0
    rejected_outlier = 0
    for point in control_points:
        values = (
            float(point.predicted_px["x"]),
            float(point.predicted_px["y"]),
            float(point.observed_px["x"]),
            float(point.observed_px["y"]),
        )
        if not all(math.isfinite(value) for value in values):
            rejected_non_finite += 1
            continue
        residual_x = values[2] - values[0]
        residual_y = values[3] - values[1]
        if math.hypot(residual_x, residual_y) > options.max_control_residual_px:
            rejected_outlier += 1
            continue
        usable.append(point)
    return FilteredControlPoints(
        total=len(control_points),
        usable=usable,
        rejected_non_finite=rejected_non_finite,
        rejected_outlier=rejected_outlier,
    )


def fit_tps_correction(
    control_points: list[TpsControlPoint],
    options: TpsOptions,
    solver_messages: list[str],
    rbf_interpolator_loader: Callable[[], Any] | None = None,
) -> TpsCorrection | None:
    if not options.enabled:
        solver_messages.append("tps: disabled")
        return None

    filtered = filter_control_points(control_points, options)
    solver_messages.append(
        "tps: control_points "
        f"total={filtered.total} "
        f"usable={len(filtered.usable)} "
        f"rejected_non_finite={filtered.rejected_non_finite} "
        f"rejected_outlier={filtered.rejected_outlier}"
    )
    if len(filtered.usable) < options.min_control_points:
        solver_messages.append(
            "tps: skipped reason=insufficient_control_points "
            f"usable={len(filtered.usable)} required={options.min_control_points}"
        )
        return None

    try:
        rbf_interpolator = (
            rbf_interpolator_loader()
            if rbf_interpolator_loader is not None
            else _load_rbf_interpolator()
        )
    except ImportError:
        solver_messages.append("tps: skipped reason=scipy_unavailable")
        return None

    coordinates = np.array(
        [
            [point.predicted_px["x"], point.predicted_px["y"]]
            for point in filtered.usable
        ],
        dtype=float,
    )
    residuals = np.array(
        [
            [
                point.observed_px["x"] - point.predicted_px["x"],
                point.observed_px["y"] - point.predicted_px["y"],
            ]
            for point in filtered.usable
        ],
        dtype=float,
    )
    rms_before_px = _rms_vector_length(residuals)
    max_residual_px = float(
        max(math.hypot(float(dx), float(dy)) for dx, dy in residuals)
    )
    try:
        interpolator = rbf_interpolator(
            coordinates,
            residuals,
            kernel="thin_plate_spline",
            smoothing=options.smoothing,
            degree=1,
        )
    except Exception as error:  # noqa: BLE001 - fit failures become diagnostics.
        solver_messages.append(f"tps: skipped reason=fit_failed error={type(error).__name__}")
        return None

    corrected_residuals = residuals - interpolator(coordinates)
    correction = TpsCorrection(
        interpolator=interpolator,
        control_points=filtered.usable,
        rms_before_px=rms_before_px,
        rms_after_px=_rms_vector_length(corrected_residuals),
        max_residual_px=max_residual_px,
    )
    solver_messages.append(
        "tps: fitted "
        f"control_points={len(filtered.usable)} "
        f"rms_before_px={correction.rms_before_px:.6f} "
        f"rms_after_px={correction.rms_after_px:.6f}"
    )
    return correction


def _load_rbf_interpolator() -> Any:
    from scipy.interpolate import RBFInterpolator

    return RBFInterpolator


def _rms_vector_length(vectors: np.ndarray) -> float:
    squared_lengths = np.sum(vectors * vectors, axis=1)
    return float(math.sqrt(float(np.mean(squared_lengths))))
