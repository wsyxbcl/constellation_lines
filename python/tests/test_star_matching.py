from solver_pipeline.projection import ProjectionContext
from solver_pipeline.star_matching import (
    CatalogCoordinate,
    CropMapping,
    MatchedStarInput,
    ResidualSanityOptions,
    build_star_matching_result,
    map_crop_centroid_to_render_px,
)


def test_map_crop_centroid_to_render_px_at_unit_scale():
    mapping = CropMapping(
        solve_crop_origin_x=2500,
        solve_crop_origin_y=1500,
        solve_crop_width=1000,
        solve_crop_height=1000,
        raw_width_px=6000,
        raw_height_px=4000,
        render_width_px=6000,
        render_height_px=4000,
    )

    point = map_crop_centroid_to_render_px((12.5, 34.0), mapping, order="xy")

    assert point == {"x": 2512.5, "y": 1534.0}


def test_map_crop_centroid_to_render_px_with_scale():
    mapping = CropMapping(
        solve_crop_origin_x=2500,
        solve_crop_origin_y=1500,
        solve_crop_width=1000,
        solve_crop_height=1000,
        raw_width_px=6000,
        raw_height_px=4000,
        render_width_px=3000,
        render_height_px=2000,
    )

    point = map_crop_centroid_to_render_px((100.0, 200.0), mapping, order="xy")

    assert point == {"x": 1300.0, "y": 850.0}


def test_build_star_matching_result_computes_residual_metrics():
    result = build_star_matching_result(
        matches=[
            MatchedStarInput(
                catalog_id=1,
                centroid=(484.0, 484.0),
                catalog_coordinate=CatalogCoordinate(ra_deg=0.0, dec_deg=0.0),
            ),
            MatchedStarInput(
                catalog_id=2,
                centroid=(466.5, 484.0),
                catalog_coordinate=CatalogCoordinate(ra_deg=1.0, dec_deg=0.0),
            ),
        ],
        mapping=_unit_mapping(),
        projection_context=_wide_projection_context(),
        sanity_options=ResidualSanityOptions(
            min_vectors=1, max_median_px=1000.0, max_rms_px=1000.0
        ),
    )

    assert result.centroid_order == "xy"
    assert result.detected[0]["position_px"] == {"x": 484.0, "y": 484.0}
    assert result.catalog[0]["projected_position_px"] == {"x": 483.5, "y": 483.5}
    assert result.matches[0]["residual_px"] == {"dx": 0.5, "dy": 0.5}
    assert result.residual_vectors[0]["from_px"] == {"x": 483.5, "y": 483.5}
    assert result.residual_vectors[0]["to_px"] == {"x": 484.0, "y": 484.0}
    assert result.rms_before_tps_px is not None
    assert result.max_residual_px is not None
    assert result.tps_usable_count == 2


def test_centroid_order_selection_uses_residual_sanity():
    result = build_star_matching_result(
        matches=[
            MatchedStarInput(
                catalog_id=1,
                centroid=(483.5, 466.0),
                catalog_coordinate=CatalogCoordinate(ra_deg=1.0, dec_deg=0.0),
            ),
            MatchedStarInput(
                catalog_id=2,
                centroid=(483.5, 466.5),
                catalog_coordinate=CatalogCoordinate(ra_deg=1.0, dec_deg=0.0),
            ),
            MatchedStarInput(
                catalog_id=3,
                centroid=(483.5, 467.0),
                catalog_coordinate=CatalogCoordinate(ra_deg=1.0, dec_deg=0.0),
            ),
        ],
        mapping=_unit_mapping(),
        projection_context=_wide_projection_context(),
        sanity_options=ResidualSanityOptions(
            min_vectors=3,
            max_median_px=20.0,
            max_rms_px=20.0,
            max_ambiguous_median_ratio=1.2,
        ),
    )

    assert result.centroid_order == "yx"
    assert result.residual_sanity_passed is True
    assert any(
        message.startswith("star_matching: centroid_order=yx")
        for message in result.messages
    )


def test_ambiguous_centroid_order_disables_tps_controls():
    result = build_star_matching_result(
        matches=[
            MatchedStarInput(
                catalog_id=index,
                centroid=(483.5, 483.5),
                catalog_coordinate=CatalogCoordinate(ra_deg=0.0, dec_deg=0.0),
            )
            for index in range(1, 7)
        ],
        mapping=_unit_mapping(),
        projection_context=_wide_projection_context(),
        sanity_options=ResidualSanityOptions(
            min_vectors=6,
            max_median_px=20.0,
            max_rms_px=20.0,
            max_ambiguous_median_ratio=1.2,
        ),
    )

    assert result.centroid_order == "ambiguous"
    assert result.residual_sanity_passed is False
    assert result.tps_usable_count == 0
    assert any("reason=ambiguous_centroid_order" in message for message in result.messages)


def test_missing_catalog_data_is_skipped_and_counted():
    result = build_star_matching_result(
        matches=[
            MatchedStarInput(catalog_id=1, centroid=(483.5, 483.5), catalog_coordinate=None),
            MatchedStarInput(
                catalog_id=2,
                centroid=(483.5, 483.5),
                catalog_coordinate=CatalogCoordinate(ra_deg=0.0, dec_deg=0.0),
            ),
        ],
        mapping=_unit_mapping(),
        projection_context=_wide_projection_context(),
        sanity_options=ResidualSanityOptions(
            min_vectors=1, max_median_px=1000.0, max_rms_px=1000.0
        ),
    )

    assert len(result.matches) == 1
    assert any(
        message == "star_matching: skipped_catalog_coordinate count=1"
        for message in result.messages
    )


def test_residual_sanity_failure_disables_tps_controls():
    result = build_star_matching_result(
        matches=[
            MatchedStarInput(
                catalog_id=index,
                centroid=(5000.0 + index, 5000.0 + index),
                catalog_coordinate=CatalogCoordinate(ra_deg=0.0, dec_deg=0.0),
            )
            for index in range(1, 8)
        ],
        mapping=_unit_mapping(),
        projection_context=_wide_projection_context(),
        sanity_options=ResidualSanityOptions(
            min_vectors=6, max_median_px=20.0, max_rms_px=20.0
        ),
    )

    assert result.residual_sanity_passed is False
    assert result.tps_usable_count == 0
    assert any(
        message.startswith("star_matching: residual_sanity status=failed")
        for message in result.messages
    )


def _unit_mapping() -> CropMapping:
    return CropMapping(
        solve_crop_origin_x=0,
        solve_crop_origin_y=0,
        solve_crop_width=1000,
        solve_crop_height=1000,
        raw_width_px=1000,
        raw_height_px=1000,
        render_width_px=1000,
        render_height_px=1000,
    )


def _wide_projection_context() -> ProjectionContext:
    return ProjectionContext(
        center_ra_rad=0.0,
        center_dec_rad=0.0,
        roll_rad=0.0,
        focal_length_mm=1000.0,
        k=0.0,
        pixel_size_mm=1.0,
        raw_width_px=1000,
        raw_height_px=1000,
    )
