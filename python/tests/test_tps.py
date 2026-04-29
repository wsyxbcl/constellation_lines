import math

from solver_pipeline.tps import (
    TpsControlPoint,
    TpsOptions,
    filter_control_points,
    fit_tps_correction,
)


def _control_point(
    identifier: str,
    predicted_x: float,
    predicted_y: float,
    observed_x: float,
    observed_y: float,
) -> TpsControlPoint:
    return TpsControlPoint(
        id=identifier,
        predicted_px={"x": predicted_x, "y": predicted_y},
        observed_px={"x": observed_x, "y": observed_y},
    )


def _synthetic_controls() -> list[TpsControlPoint]:
    controls: list[TpsControlPoint] = []
    index = 0
    for y in (0.0, 100.0, 200.0):
        for x in (0.0, 100.0, 200.0, 300.0):
            dx = 5.0 + 0.01 * x
            dy = -3.0 + 0.02 * y
            controls.append(_control_point(f"cp-{index}", x, y, x + dx, y + dy))
            index += 1
    return controls


def test_filter_control_points_rejects_non_finite_values():
    options = TpsOptions(enabled=True, max_control_residual_px=150.0)
    points = [
        _control_point("valid", 0.0, 0.0, 5.0, 5.0),
        _control_point("nan", math.nan, 0.0, 5.0, 5.0),
        _control_point("inf", 0.0, 0.0, math.inf, 5.0),
    ]

    result = filter_control_points(points, options)

    assert result.total == 3
    assert result.rejected_non_finite == 2
    assert result.rejected_outlier == 0
    assert [point.id for point in result.usable] == ["valid"]


def test_filter_control_points_rejects_residual_outliers_deterministically():
    options = TpsOptions(enabled=True, max_control_residual_px=10.0)
    points = [
        _control_point("valid", 0.0, 0.0, 3.0, 4.0),
        _control_point("outlier", 0.0, 0.0, 11.0, 0.0),
    ]

    result = filter_control_points(points, options)

    assert result.total == 2
    assert result.rejected_non_finite == 0
    assert result.rejected_outlier == 1
    assert [point.id for point in result.usable] == ["valid"]


def test_fit_tps_correction_skips_insufficient_control_points_with_diagnostic():
    messages: list[str] = []
    options = TpsOptions(enabled=True, min_control_points=12)

    correction = fit_tps_correction(_synthetic_controls()[:6], options, messages)

    assert correction is None
    assert messages[-1] == (
        "tps: skipped reason=insufficient_control_points usable=6 required=12"
    )


def test_fit_tps_correction_skips_when_scipy_is_unavailable():
    messages: list[str] = []
    options = TpsOptions(enabled=True, min_control_points=12)

    def raise_import_error():
        raise ImportError("missing scipy")

    correction = fit_tps_correction(
        _synthetic_controls(),
        options,
        messages,
        rbf_interpolator_loader=raise_import_error,
    )

    assert correction is None
    assert "tps: skipped reason=scipy_unavailable" in messages


def test_fit_tps_correction_reduces_synthetic_residual_rms():
    messages: list[str] = []
    options = TpsOptions(enabled=True, min_control_points=12)

    correction = fit_tps_correction(_synthetic_controls(), options, messages)

    assert correction is not None
    assert correction.rms_after_px < correction.rms_before_px
    assert correction.rms_after_px < 1e-6
    corrected = correction.correct_point_px({"x": 150.0, "y": 50.0})
    assert math.isfinite(corrected["x"])
    assert math.isfinite(corrected["y"])
    assert any(message.startswith("tps: fitted ") for message in messages)
