import json

from solver_pipeline.annotation import SCHEMA_VERSION
from solver_pipeline.annotations import (
    ImageInfo,
    PlateSolution,
    ProjectionInfo,
    QualityInfo,
    SampledLine,
    SourceGeometry,
    SolverResult,
    build_annotation_document,
)
from solver_pipeline.pipeline import write_json_atomic


def fake_result() -> SolverResult:
    return SolverResult(
        image=ImageInfo(
            width_px=1000,
            height_px=667,
            render_image_path="render.jpg",
        ),
        source_geometry=SourceGeometry(
            raw_path="source.CR3",
            render_image_path="render.jpg",
            raw_width_px=1200,
            raw_height_px=800,
        ),
        plate_solution=PlateSolution(
            center_ra_deg=84.0,
            center_dec_deg=22.0,
            roll_deg=12.5,
            solver="tetra3",
            matched_star_count=2,
        ),
        projection=ProjectionInfo(
            focal_length_mm=20.5,
            k=1.0,
            pixel_size_mm=0.006,
            center_x_px=499.5,
            center_y_px=333.0,
        ),
        constellation_lines=[
            SampledLine(
                id="line-1",
                constellation=None,
                from_catalog_id=None,
                to_catalog_id=None,
                points_px=[
                    {"x": 1.0, "y": 2.0},
                    {"x": 3.0, "y": 4.0},
                ],
                visible=True,
            )
        ],
        solver_messages=[
            "matched star coordinates omitted: solve crop coordinates are not render-image pixels"
        ],
    )


def test_build_annotation_document_uses_m1_shape_without_mask_or_style():
    annotation = build_annotation_document(fake_result())

    assert annotation["schema_version"] == SCHEMA_VERSION
    assert "mask" not in annotation
    assert "style" not in annotation
    assert {
        "schema_version",
        "metadata",
        "image",
        "source_geometry",
        "plate_solution",
        "projection",
        "quality",
        "stars",
        "constellations",
        "diagnostics",
    }.issubset(annotation)


def test_projection_parameters_are_typed_ptgui_values():
    annotation = build_annotation_document(fake_result())

    assert annotation["projection"]["model"] == "ptgui_fisheye"
    assert annotation["projection"]["parameters"] == {
        "focal_length_mm": 20.5,
        "k": 1.0,
        "pixel_size_mm": 0.006,
    }


def test_build_annotation_document_can_emit_tps_quality_and_debug_metadata():
    result = fake_result()
    result = SolverResult(
        image=result.image,
        source_geometry=result.source_geometry,
        plate_solution=result.plate_solution,
        projection=ProjectionInfo(
            focal_length_mm=result.projection.focal_length_mm,
            k=result.projection.k,
            pixel_size_mm=result.projection.pixel_size_mm,
            center_x_px=result.projection.center_x_px,
            center_y_px=result.projection.center_y_px,
            residual_correction_enabled=True,
            residual_correction_model="thin_plate_spline",
        ),
        constellation_lines=result.constellation_lines,
        solver_messages=result.solver_messages,
        quality=QualityInfo(
            status="ok",
            rms_before_tps_px=12.5,
            rms_after_tps_px=2.0,
            max_residual_px=25.0,
        ),
        tps_control_points=[
            {
                "id": "cp-1",
                "used_for_tps": True,
                "predicted_px": {"x": 1.0, "y": 2.0},
                "observed_px": {"x": 2.0, "y": 3.0},
            }
        ],
    )

    annotation = build_annotation_document(result)

    assert annotation["projection"]["residual_correction"] == {
        "enabled": True,
        "model": "thin_plate_spline",
    }
    assert annotation["quality"]["rms_before_tps_px"] == 12.5
    assert annotation["quality"]["rms_after_tps_px"] == 2.0
    assert annotation["quality"]["max_residual_px"] == 25.0
    assert annotation["diagnostics"]["tps_control_points"] == [
        {
            "id": "cp-1",
            "used_for_tps": True,
            "predicted_px": {"x": 1.0, "y": 2.0},
            "observed_px": {"x": 2.0, "y": 3.0},
        }
    ]


def test_ambiguous_match_coordinates_leave_star_arrays_empty_with_message():
    annotation = build_annotation_document(fake_result())

    assert annotation["stars"] == {"detected": [], "catalog": [], "matches": []}
    assert "solve crop coordinates" in annotation["diagnostics"]["solver_messages"][0]


def test_build_annotation_document_emits_star_matching_data():
    result = fake_result()
    result = SolverResult(
        image=result.image,
        source_geometry=result.source_geometry,
        plate_solution=result.plate_solution,
        projection=result.projection,
        constellation_lines=result.constellation_lines,
        solver_messages=["star_matching: centroid_order=xy"],
        quality=QualityInfo(rms_before_tps_px=3.0, max_residual_px=5.0),
        stars={
            "detected": [
                {
                    "id": "detected-1",
                    "position_px": {"x": 10.0, "y": 20.0},
                    "brightness": None,
                }
            ],
            "catalog": [
                {
                    "id": "hip-1",
                    "catalog": "hipparcos",
                    "ra_deg": 1.0,
                    "dec_deg": 2.0,
                    "magnitude": None,
                    "projected_position_px": {"x": 11.0, "y": 21.0},
                }
            ],
            "matches": [
                {
                    "detected_id": "detected-1",
                    "catalog_id": "hip-1",
                    "used_for_fit": True,
                    "residual_px": {"dx": -1.0, "dy": -1.0},
                }
            ],
        },
        residual_vectors=[
            {
                "catalog_id": "hip-1",
                "from_px": {"x": 11.0, "y": 21.0},
                "to_px": {"x": 10.0, "y": 20.0},
                "used_for_fit": True,
            }
        ],
    )

    annotation = build_annotation_document(result)

    assert len(annotation["stars"]["detected"]) == 1
    assert len(annotation["stars"]["catalog"]) == 1
    assert len(annotation["stars"]["matches"]) == 1
    assert len(annotation["diagnostics"]["residual_vectors"]) == 1
    assert annotation["quality"]["rms_before_tps_px"] == 3.0
    assert annotation["quality"]["max_residual_px"] == 5.0


def test_write_json_atomic_replaces_destination_with_parseable_json(tmp_path):
    output_path = tmp_path / "annotation.json"
    output_path.write_text("old-content", encoding="utf-8")

    write_json_atomic(output_path, build_annotation_document(fake_result()))

    written = json.loads(output_path.read_text(encoding="utf-8"))
    assert written["schema_version"] == SCHEMA_VERSION
    assert not list(tmp_path.glob("*.tmp"))
