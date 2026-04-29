use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::error::Error;
use std::fmt;

pub const SCHEMA_VERSION: &str = "0.1.0";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AnnotationDocument {
    pub schema_version: String,
    pub metadata: Metadata,
    pub image: ImageInfo,
    pub source_geometry: SourceGeometry,
    pub plate_solution: PlateSolution,
    pub projection: Projection,
    pub quality: Quality,
    pub stars: Stars,
    pub constellations: Constellations,
    pub diagnostics: Diagnostics,
    pub mask: Option<MaskMetadata>,
    pub style: Option<StyleMetadata>,
}

impl AnnotationDocument {
    pub fn validate_basic(&self) -> Result<(), AnnotationError> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(AnnotationError::UnsupportedSchemaVersion {
                expected: SCHEMA_VERSION,
                actual: self.schema_version.clone(),
            });
        }
        if self.image.width_px == 0 {
            return Err(AnnotationError::InvalidImageWidth {
                width_px: self.image.width_px,
            });
        }
        if self.image.height_px == 0 {
            return Err(AnnotationError::InvalidImageHeight {
                height_px: self.image.height_px,
            });
        }
        for line in &self.constellations.lines {
            if line.points_px.len() < 2 {
                return Err(AnnotationError::ConstellationLineTooShort {
                    line_id: line.id.clone(),
                    point_count: line.points_px.len(),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnnotationError {
    UnsupportedSchemaVersion {
        expected: &'static str,
        actual: String,
    },
    InvalidImageWidth {
        width_px: u32,
    },
    InvalidImageHeight {
        height_px: u32,
    },
    ConstellationLineTooShort {
        line_id: String,
        point_count: usize,
    },
}

impl fmt::Display for AnnotationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchemaVersion { expected, actual } => {
                write!(
                    f,
                    "unsupported schema version '{actual}', expected '{expected}'"
                )
            }
            Self::InvalidImageWidth { width_px } => {
                write!(f, "image width must be greater than zero, got {width_px}")
            }
            Self::InvalidImageHeight { height_px } => {
                write!(f, "image height must be greater than zero, got {height_px}")
            }
            Self::ConstellationLineTooShort {
                line_id,
                point_count,
            } => {
                write!(
                    f,
                    "constellation line '{line_id}' must have at least two points, got {point_count}"
                )
            }
        }
    }
}

impl Error for AnnotationError {}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Metadata {
    pub created_by: String,
    pub created_at: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ImageInfo {
    pub width_px: u32,
    pub height_px: u32,
    pub coordinate_frame: CoordinateFrame,
    pub render_image_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CoordinateFrame {
    RenderImageTopLeftPx,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SourceGeometry {
    pub raw_path: Option<String>,
    pub render_image_path: Option<String>,
    pub assumption: GeometryAssumption,
    pub operations_forbidden: Vec<String>,
    pub raw_width_px: Option<u32>,
    pub raw_height_px: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GeometryAssumption {
    RawAndRenderImageSameGeometry,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlateSolution {
    pub center_ra_deg: f64,
    pub center_dec_deg: f64,
    pub roll_deg: f64,
    pub solver: String,
    pub field_of_view_deg: Option<f64>,
    pub matched_star_count: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Projection {
    pub model: ProjectionModel,
    pub parameters: PtguiFisheyeParameters,
    pub center_px: PointPx,
    pub residual_correction: Option<ResidualCorrection>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProjectionModel {
    PtguiFisheye,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PtguiFisheyeParameters {
    pub focal_length_mm: f64,
    pub k: f64,
    pub pixel_size_mm: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ResidualCorrection {
    pub enabled: bool,
    pub model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Quality {
    pub status: QualityStatus,
    pub rms_before_tps_px: Option<f64>,
    pub rms_after_tps_px: Option<f64>,
    pub max_residual_px: Option<f64>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum QualityStatus {
    Unknown,
    Ok,
    Warning,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Stars {
    pub detected: Vec<DetectedStar>,
    pub catalog: Vec<CatalogStar>,
    pub matches: Vec<StarMatch>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DetectedStar {
    pub id: String,
    pub position_px: PointPx,
    pub brightness: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CatalogStar {
    pub id: String,
    pub catalog: String,
    pub ra_deg: f64,
    pub dec_deg: f64,
    pub magnitude: Option<f64>,
    pub projected_position_px: Option<PointPx>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StarMatch {
    pub detected_id: String,
    pub catalog_id: String,
    pub used_for_fit: bool,
    pub residual_px: Option<VectorPx>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Constellations {
    pub lines: Vec<ConstellationLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ConstellationLine {
    pub id: String,
    pub constellation: Option<String>,
    pub from_catalog_id: Option<String>,
    pub to_catalog_id: Option<String>,
    pub points_px: Vec<PointPx>,
    pub visible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Diagnostics {
    pub residual_vectors: Vec<ResidualVector>,
    pub solver_messages: Option<Vec<String>>,
    pub tps_control_points: Option<Vec<Value>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ResidualVector {
    pub catalog_id: String,
    pub from_px: PointPx,
    pub to_px: PointPx,
    pub used_for_fit: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MaskMetadata {
    pub path: String,
    pub semantics: MaskSemantics,
    pub feather_radius_px: f64,
    pub invert: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MaskSemantics {
    WhiteShowsOverlayBlackHidesOverlay,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StyleMetadata {
    pub path: Option<String>,
    pub inline: Option<Value>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct PointPx {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct VectorPx {
    pub dx: f64,
    pub dy: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINIMAL_FIXTURE: &str =
        include_str!("../../../examples/fixtures/minimal_annotation.json");

    #[test]
    fn parses_fixture_and_roundtrips() {
        let document: AnnotationDocument = serde_json::from_str(MINIMAL_FIXTURE).unwrap();
        document.validate_basic().unwrap();
        assert_eq!(document.schema_version, SCHEMA_VERSION);
        assert_eq!(document.image.width_px, 1000);
        assert_eq!(document.image.height_px, 667);
        assert_eq!(
            document.image.coordinate_frame,
            CoordinateFrame::RenderImageTopLeftPx
        );
        assert_eq!(
            document.mask.as_ref().unwrap().semantics,
            MaskSemantics::WhiteShowsOverlayBlackHidesOverlay
        );
        assert!(document.constellations.lines[0].points_px.len() >= 2);

        let serialized = serde_json::to_string_pretty(&document).unwrap();
        let reparsed: AnnotationDocument = serde_json::from_str(&serialized).unwrap();
        reparsed.validate_basic().unwrap();
    }

    #[test]
    fn annotation_without_mask_or_style_is_valid() {
        let mut value: serde_json::Value = serde_json::from_str(MINIMAL_FIXTURE).unwrap();
        let object = value.as_object_mut().unwrap();
        object.remove("mask");
        object.remove("style");

        let document: AnnotationDocument = serde_json::from_value(value).unwrap();

        assert!(document.mask.is_none());
        assert!(document.style.is_none());
        document.validate_basic().unwrap();
    }

    #[test]
    fn invalid_enum_variant_fails_to_parse() {
        let mut value: serde_json::Value = serde_json::from_str(MINIMAL_FIXTURE).unwrap();
        value["image"]["coordinate_frame"] = serde_json::json!("raw_sensor_px");

        let result = serde_json::from_value::<AnnotationDocument>(value);

        assert!(result.is_err());
    }

    #[test]
    fn extra_fields_on_objects_are_tolerated() {
        let mut value: serde_json::Value = serde_json::from_str(MINIMAL_FIXTURE).unwrap();
        value["image"]["future_field"] = serde_json::json!("kept-for-forward-compatibility");

        let document: AnnotationDocument = serde_json::from_value(value).unwrap();

        document.validate_basic().unwrap();
        assert_eq!(document.image.width_px, 1000);
    }

    #[test]
    fn line_with_fewer_than_two_points_fails_basic_validation() {
        let mut value: serde_json::Value = serde_json::from_str(MINIMAL_FIXTURE).unwrap();
        value["constellations"]["lines"][0]["points_px"] = serde_json::json!([
            {
                "x": 400.0,
                "y": 280.0
            }
        ]);
        let document: AnnotationDocument = serde_json::from_value(value).unwrap();

        let error = document.validate_basic().unwrap_err();

        assert_eq!(
            error,
            AnnotationError::ConstellationLineTooShort {
                line_id: "orion-1".to_string(),
                point_count: 1,
            }
        );
    }

    #[test]
    fn zero_image_width_fails_basic_validation() {
        let mut value: serde_json::Value = serde_json::from_str(MINIMAL_FIXTURE).unwrap();
        value["image"]["width_px"] = serde_json::json!(0);
        let document: AnnotationDocument = serde_json::from_value(value).unwrap();

        let error = document.validate_basic().unwrap_err();

        assert_eq!(error, AnnotationError::InvalidImageWidth { width_px: 0 });
    }

    #[test]
    fn unsupported_schema_version_fails_basic_validation() {
        let mut value: serde_json::Value = serde_json::from_str(MINIMAL_FIXTURE).unwrap();
        value["schema_version"] = serde_json::json!("0.2.0");
        let document: AnnotationDocument = serde_json::from_value(value).unwrap();

        let error = document.validate_basic().unwrap_err();

        assert_eq!(
            error,
            AnnotationError::UnsupportedSchemaVersion {
                expected: SCHEMA_VERSION,
                actual: "0.2.0".to_string(),
            }
        );
    }
}
