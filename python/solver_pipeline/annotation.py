import json
from pathlib import Path
from typing import Any

SCHEMA_VERSION = "0.1.0"


def build_minimal_annotation() -> dict[str, Any]:
    return {
        "schema_version": SCHEMA_VERSION,
        "metadata": {
            "created_by": "solver_pipeline",
            "created_at": None,
            "notes": "Minimal schema fixture for tests.",
        },
        "image": {
            "width_px": 1000,
            "height_px": 667,
            "coordinate_frame": "render_image_top_left_px",
            "render_image_path": "example/render.jpg",
        },
        "source_geometry": {
            "raw_path": "example/source.CR3",
            "render_image_path": "example/render.jpg",
            "assumption": "raw_and_render_image_same_geometry",
            "operations_forbidden": [
                "crop",
                "resize",
                "rotate",
                "perspective_correction",
                "lens_correction",
            ],
            "raw_width_px": 1000,
            "raw_height_px": 667,
        },
        "plate_solution": {
            "center_ra_deg": 84.0,
            "center_dec_deg": 22.0,
            "roll_deg": 12.5,
            "solver": "tetra3",
            "field_of_view_deg": 72.0,
            "matched_star_count": 1,
        },
        "projection": {
            "model": "ptgui_fisheye",
            "parameters": {
                "focal_length_mm": 20.5,
                "k": 1.0,
                "pixel_size_mm": 0.006,
            },
            "center_px": {
                "x": 499.5,
                "y": 333.0,
            },
            "residual_correction": {
                "enabled": False,
                "model": "none",
            },
        },
        "quality": {
            "status": "unknown",
            "rms_before_tps_px": None,
            "rms_after_tps_px": None,
            "max_residual_px": None,
            "warnings": [],
        },
        "stars": {
            "detected": [
                {
                    "id": "detected-1",
                    "position_px": {
                        "x": 510.0,
                        "y": 320.0,
                    },
                    "brightness": 12345.0,
                }
            ],
            "catalog": [
                {
                    "id": "hip-1",
                    "catalog": "hipparcos",
                    "ra_deg": 83.8221,
                    "dec_deg": 22.0145,
                    "magnitude": 1.2,
                    "projected_position_px": {
                        "x": 512.0,
                        "y": 318.5,
                    },
                }
            ],
            "matches": [
                {
                    "detected_id": "detected-1",
                    "catalog_id": "hip-1",
                    "used_for_fit": True,
                    "residual_px": {
                        "dx": -2.0,
                        "dy": 1.5,
                    },
                }
            ],
        },
        "constellations": {
            "lines": [
                {
                    "id": "orion-1",
                    "constellation": "Orion",
                    "from_catalog_id": "hip-1",
                    "to_catalog_id": "hip-2",
                    "points_px": [
                        {
                            "x": 400.0,
                            "y": 280.0,
                        },
                        {
                            "x": 460.0,
                            "y": 300.0,
                        },
                        {
                            "x": 520.0,
                            "y": 330.0,
                        },
                    ],
                    "visible": True,
                }
            ]
        },
        "diagnostics": {
            "residual_vectors": [
                {
                    "catalog_id": "hip-1",
                    "from_px": {
                        "x": 512.0,
                        "y": 318.5,
                    },
                    "to_px": {
                        "x": 510.0,
                        "y": 320.0,
                    },
                    "used_for_fit": True,
                }
            ],
            "solver_messages": [],
            "tps_control_points": [],
        },
        "mask": {
            "path": "example/sky_mask.png",
            "semantics": "white_shows_overlay_black_hides_overlay",
            "feather_radius_px": 4.0,
            "invert": False,
        },
        "style": {
            "path": "example/style.json",
            "inline": {
                "line_color": "#ffffff",
                "line_opacity": 0.75,
            },
        },
    }


def write_annotation_json(path: str | Path, annotation: dict[str, Any]) -> None:
    output_path = Path(path)
    output_path.write_text(
        json.dumps(annotation, indent=2, ensure_ascii=False) + "\n",
        encoding="utf-8",
    )
