import json

from solver_pipeline.annotation import (
    SCHEMA_VERSION,
    build_minimal_annotation,
    write_annotation_json,
)


def test_build_minimal_annotation_uses_schema_version():
    annotation = build_minimal_annotation()

    assert annotation["schema_version"] == SCHEMA_VERSION


def test_build_minimal_annotation_has_required_top_level_keys():
    annotation = build_minimal_annotation()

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
    }.issubset(annotation.keys())


def test_projection_parameters_are_explicit_ptgui_fields():
    annotation = build_minimal_annotation()

    assert set(annotation["projection"]["parameters"]) == {
        "focal_length_mm",
        "k",
        "pixel_size_mm",
    }


def test_diagnostics_residual_vectors_is_a_list():
    annotation = build_minimal_annotation()

    assert isinstance(annotation["diagnostics"]["residual_vectors"], list)


def test_write_annotation_json_writes_parseable_json(tmp_path):
    annotation = build_minimal_annotation()
    output_path = tmp_path / "annotation.json"

    write_annotation_json(output_path, annotation)

    with output_path.open("r", encoding="utf-8") as file:
        written = json.load(file)
    assert written["schema_version"] == SCHEMA_VERSION
