use annotation_schema::{AnnotationDocument, AnnotationError, CoordinateFrame};
use image::{DynamicImage, GenericImageView, RgbaImage};
use thiserror::Error;
use tiny_skia::{Color, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderStyle {
    pub line_rgb: [u8; 3],
    pub line_opacity: f32,
    pub line_width_px: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RenderOptions {
    pub style: RenderStyle,
}

impl Default for RenderStyle {
    fn default() -> Self {
        Self {
            line_rgb: [255, 255, 255],
            line_opacity: 0.8,
            line_width_px: 2.0,
        }
    }
}

#[derive(Debug, Error, PartialEq)]
pub enum RenderError {
    #[error("invalid annotation: {0}")]
    InvalidAnnotation(String),
    #[error("unsupported coordinate frame")]
    UnsupportedCoordinateFrame,
    #[error(
        "image dimensions do not match annotation: expected {expected_width}x{expected_height}, got {actual_width}x{actual_height}"
    )]
    DimensionMismatch {
        expected_width: u32,
        expected_height: u32,
        actual_width: u32,
        actual_height: u32,
    },
}

pub fn render_overlay(
    width: u32,
    height: u32,
    annotation: &AnnotationDocument,
    options: &RenderOptions,
) -> Result<RgbaImage, RenderError> {
    validate_annotation_for_render(annotation)?;
    if width != annotation.image.width_px || height != annotation.image.height_px {
        return Err(RenderError::DimensionMismatch {
            expected_width: annotation.image.width_px,
            expected_height: annotation.image.height_px,
            actual_width: width,
            actual_height: height,
        });
    }

    let mut pixmap = Pixmap::new(width, height).ok_or_else(|| {
        RenderError::InvalidAnnotation(format!("invalid render dimensions {width}x{height}"))
    })?;
    let mut paint = Paint::default();
    paint.set_color(style_color(options.style));
    let stroke = Stroke {
        width: options.style.line_width_px.max(0.0),
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };

    for line in &annotation.constellations.lines {
        if !line.visible || line.points_px.len() < 2 {
            continue;
        }
        for segment in line.points_px.windows(2) {
            let start = segment[0];
            let end = segment[1];
            if !start.x.is_finite()
                || !start.y.is_finite()
                || !end.x.is_finite()
                || !end.y.is_finite()
            {
                continue;
            }
            let mut builder = PathBuilder::new();
            builder.move_to(start.x as f32, start.y as f32);
            builder.line_to(end.x as f32, end.y as f32);
            if let Some(path) = builder.finish() {
                pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
            }
        }
    }

    RgbaImage::from_raw(width, height, pixmap.data().to_vec()).ok_or_else(|| {
        RenderError::InvalidAnnotation("failed to convert overlay pixmap".to_string())
    })
}

pub fn render_composite(
    base: &DynamicImage,
    annotation: &AnnotationDocument,
    options: &RenderOptions,
) -> Result<RgbaImage, RenderError> {
    let (actual_width, actual_height) = base.dimensions();
    if actual_width != annotation.image.width_px || actual_height != annotation.image.height_px {
        return Err(RenderError::DimensionMismatch {
            expected_width: annotation.image.width_px,
            expected_height: annotation.image.height_px,
            actual_width,
            actual_height,
        });
    }
    let overlay = render_overlay(actual_width, actual_height, annotation, options)?;
    let mut composite = base.to_rgba8();
    alpha_composite(&mut composite, &overlay);
    Ok(composite)
}

fn validate_annotation_for_render(annotation: &AnnotationDocument) -> Result<(), RenderError> {
    annotation
        .validate_basic()
        .map_err(|error: AnnotationError| RenderError::InvalidAnnotation(error.to_string()))?;
    match annotation.image.coordinate_frame {
        CoordinateFrame::RenderImageTopLeftPx => Ok(()),
    }
}

fn style_color(style: RenderStyle) -> Color {
    let [red, green, blue] = style.line_rgb;
    Color::from_rgba8(
        red,
        green,
        blue,
        (style.line_opacity.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

fn alpha_composite(base: &mut RgbaImage, overlay: &RgbaImage) {
    for (base_pixel, overlay_pixel) in base.pixels_mut().zip(overlay.pixels()) {
        let overlay_alpha = f32::from(overlay_pixel[3]) / 255.0;
        if overlay_alpha == 0.0 {
            continue;
        }
        let base_alpha = f32::from(base_pixel[3]) / 255.0;
        let output_alpha = overlay_alpha + base_alpha * (1.0 - overlay_alpha);
        for channel in 0..3 {
            let overlay_value = f32::from(overlay_pixel[channel]);
            let base_value = f32::from(base_pixel[channel]);
            let output_value = if output_alpha == 0.0 {
                0.0
            } else {
                (overlay_value * overlay_alpha + base_value * base_alpha * (1.0 - overlay_alpha))
                    / output_alpha
            };
            base_pixel[channel] = output_value.round().clamp(0.0, 255.0) as u8;
        }
        base_pixel[3] = (output_alpha * 255.0).round().clamp(0.0, 255.0) as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use annotation_schema::AnnotationDocument;
    use image::{DynamicImage, Rgba, RgbaImage};

    const MINIMAL_FIXTURE: &str =
        include_str!("../../../examples/fixtures/minimal_annotation.json");

    fn annotation_with_lines(lines: serde_json::Value) -> AnnotationDocument {
        let mut value: serde_json::Value = serde_json::from_str(MINIMAL_FIXTURE).unwrap();
        value["image"]["width_px"] = serde_json::json!(100);
        value["image"]["height_px"] = serde_json::json!(80);
        value["constellations"]["lines"] = lines;
        serde_json::from_value(value).unwrap()
    }

    fn default_options() -> RenderOptions {
        RenderOptions {
            style: RenderStyle {
                line_rgb: [255, 255, 255],
                line_opacity: 0.8,
                line_width_px: 2.0,
            },
        }
    }

    fn non_transparent_pixel_count(image: &RgbaImage) -> usize {
        image.pixels().filter(|pixel| pixel[3] != 0).count()
    }

    #[test]
    fn empty_annotation_renders_transparent_overlay() {
        let annotation = annotation_with_lines(serde_json::json!([]));

        let overlay = render_overlay(100, 80, &annotation, &default_options()).unwrap();

        assert_eq!(overlay.dimensions(), (100, 80));
        assert_eq!(non_transparent_pixel_count(&overlay), 0);
    }

    #[test]
    fn known_line_renders_non_transparent_overlay_pixels() {
        let annotation = annotation_with_lines(serde_json::json!([
            {
                "id": "line-1",
                "constellation": null,
                "from_catalog_id": null,
                "to_catalog_id": null,
                "points_px": [{"x": 10.0, "y": 10.0}, {"x": 90.0, "y": 70.0}],
                "visible": true
            }
        ]));

        let overlay = render_overlay(100, 80, &annotation, &default_options()).unwrap();

        assert!(non_transparent_pixel_count(&overlay) > 0);
    }

    #[test]
    fn composite_changes_base_pixels_under_line() {
        let annotation = annotation_with_lines(serde_json::json!([
            {
                "id": "line-1",
                "constellation": null,
                "from_catalog_id": null,
                "to_catalog_id": null,
                "points_px": [{"x": 10.0, "y": 10.0}, {"x": 90.0, "y": 70.0}],
                "visible": true
            }
        ]));
        let base =
            DynamicImage::ImageRgba8(RgbaImage::from_pixel(100, 80, Rgba([10, 20, 30, 255])));

        let composite = render_composite(&base, &annotation, &default_options()).unwrap();

        assert_ne!(composite, base.to_rgba8());
    }

    #[test]
    fn dimension_mismatch_returns_error() {
        let annotation = annotation_with_lines(serde_json::json!([]));
        let base = DynamicImage::ImageRgba8(RgbaImage::new(101, 80));

        let error = render_composite(&base, &annotation, &default_options()).unwrap_err();

        assert_eq!(
            error,
            RenderError::DimensionMismatch {
                expected_width: 100,
                expected_height: 80,
                actual_width: 101,
                actual_height: 80,
            }
        );
    }

    #[test]
    fn out_of_bounds_segment_does_not_panic() {
        let annotation = annotation_with_lines(serde_json::json!([
            {
                "id": "line-1",
                "constellation": null,
                "from_catalog_id": null,
                "to_catalog_id": null,
                "points_px": [{"x": -1000.0, "y": -1000.0}, {"x": 1000.0, "y": 1000.0}],
                "visible": true
            }
        ]));

        let overlay = render_overlay(100, 80, &annotation, &default_options()).unwrap();

        assert_eq!(overlay.dimensions(), (100, 80));
    }

    #[test]
    fn renders_minimal_fixture_on_matching_synthetic_image() {
        let annotation: AnnotationDocument = serde_json::from_str(MINIMAL_FIXTURE).unwrap();
        let base = DynamicImage::ImageRgba8(RgbaImage::from_pixel(
            annotation.image.width_px,
            annotation.image.height_px,
            Rgba([0, 0, 0, 255]),
        ));

        let composite = render_composite(&base, &annotation, &default_options()).unwrap();

        assert_eq!(
            composite.dimensions(),
            (annotation.image.width_px, annotation.image.height_px)
        );
        assert_ne!(composite, base.to_rgba8());
    }
}
