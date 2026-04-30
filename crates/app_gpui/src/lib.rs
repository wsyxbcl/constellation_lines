use annotation_schema::{AnnotationDocument, PointPx};
use image::{DynamicImage, GenericImageView, Rgba, RgbaImage};
use render_core::{render_composite, render_overlay, RenderOptions};
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ViewerError {
    #[error("usage: app_gpui [--image <path>] --annotation <path>")]
    Usage,
    #[error("annotation image.render_image_path is missing; pass --image <path>")]
    MissingImagePath,
    #[error("image does not exist: {0}")]
    ImageDoesNotExist(PathBuf),
    #[error("annotation does not exist: {0}")]
    AnnotationDoesNotExist(PathBuf),
    #[error("image dimensions do not match annotation: expected {expected_width}x{expected_height}, got {actual_width}x{actual_height}")]
    DimensionMismatch {
        expected_width: u32,
        expected_height: u32,
        actual_width: u32,
        actual_height: u32,
    },
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Image(#[from] image::ImageError),
    #[error(transparent)]
    Render(#[from] render_core::RenderError),
    #[error(transparent)]
    Annotation(#[from] annotation_schema::AnnotationError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewerArgs {
    pub image_path: Option<PathBuf>,
    pub annotation_path: PathBuf,
}

impl ViewerArgs {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, ViewerError> {
        let mut image_path = None;
        let mut annotation_path = None;
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--image" => image_path = args.next().map(PathBuf::from),
                "--annotation" => annotation_path = args.next().map(PathBuf::from),
                _ => return Err(ViewerError::Usage),
            }
        }
        Ok(Self {
            image_path,
            annotation_path: annotation_path.ok_or(ViewerError::Usage)?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayerState {
    pub lines: bool,
    pub detected: bool,
    pub catalog: bool,
    pub matches: bool,
    pub residuals: bool,
}

impl Default for LayerState {
    fn default() -> Self {
        Self {
            lines: true,
            detected: true,
            catalog: true,
            matches: true,
            residuals: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiagnosticsSummary {
    pub image_size: (u32, u32),
    pub matched_stars: usize,
    pub residual_vectors: usize,
    pub rms_before_tps_px: Option<f64>,
    pub rms_after_tps_px: Option<f64>,
    pub max_residual_px: Option<f64>,
    pub tps_status: String,
    pub centroid_order: String,
}

impl DiagnosticsSummary {
    pub fn from_annotation(annotation: &AnnotationDocument) -> Self {
        let messages = annotation
            .diagnostics
            .solver_messages
            .as_deref()
            .unwrap_or(&[]);
        Self {
            image_size: (annotation.image.width_px, annotation.image.height_px),
            matched_stars: annotation.stars.matches.len(),
            residual_vectors: annotation.diagnostics.residual_vectors.len(),
            rms_before_tps_px: annotation.quality.rms_before_tps_px,
            rms_after_tps_px: annotation.quality.rms_after_tps_px,
            max_residual_px: annotation.quality.max_residual_px,
            tps_status: tps_status(annotation, messages),
            centroid_order: centroid_order(messages),
        }
    }
}

#[derive(Debug)]
pub struct ViewerProject {
    pub image_path: PathBuf,
    pub annotation_path: PathBuf,
    pub image: DynamicImage,
    pub annotation: AnnotationDocument,
    pub summary: DiagnosticsSummary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportPaths {
    pub composite: PathBuf,
    pub overlay: PathBuf,
}

pub fn load_project(args: ViewerArgs) -> Result<ViewerProject, ViewerError> {
    if !args.annotation_path.exists() {
        return Err(ViewerError::AnnotationDoesNotExist(args.annotation_path));
    }
    let annotation_text = fs::read_to_string(&args.annotation_path)?;
    let annotation: AnnotationDocument = serde_json::from_str(&annotation_text)?;
    annotation.validate_basic()?;
    let image_path = resolve_image_path(&args, &annotation)?;
    if !image_path.exists() {
        return Err(ViewerError::ImageDoesNotExist(image_path));
    }
    let image = image::open(&image_path)?;
    let (actual_width, actual_height) = image.dimensions();
    if actual_width != annotation.image.width_px || actual_height != annotation.image.height_px {
        return Err(ViewerError::DimensionMismatch {
            expected_width: annotation.image.width_px,
            expected_height: annotation.image.height_px,
            actual_width,
            actual_height,
        });
    }
    let summary = DiagnosticsSummary::from_annotation(&annotation);
    Ok(ViewerProject {
        image_path,
        annotation_path: args.annotation_path,
        image,
        annotation,
        summary,
    })
}

pub fn default_export_paths(annotation_path: &Path) -> ExportPaths {
    let dir = annotation_path.parent().unwrap_or(Path::new("."));
    ExportPaths {
        composite: dir.join("gpui-composite.png"),
        overlay: dir.join("gpui-overlay.png"),
    }
}

pub fn preview_path_for_annotation(annotation_path: &Path, generation: u64) -> PathBuf {
    let dir = annotation_path.parent().unwrap_or(Path::new("."));
    dir.join(format!("gpui-preview-{generation:06}.png"))
}

pub fn export_outputs(project: &ViewerProject) -> Result<ExportPaths, ViewerError> {
    let paths = default_export_paths(&project.annotation_path);
    let options = RenderOptions::default();
    let composite = render_composite(&project.image, &project.annotation, &options)?;
    let overlay = render_overlay(
        project.annotation.image.width_px,
        project.annotation.image.height_px,
        &project.annotation,
        &options,
    )?;
    composite.save(&paths.composite)?;
    overlay.save(&paths.overlay)?;
    Ok(paths)
}

pub fn render_preview_png(
    project: &ViewerProject,
    layers: &LayerState,
    output_path: &Path,
) -> Result<(), ViewerError> {
    let options = RenderOptions::default();
    let mut image = if layers.lines {
        render_composite(&project.image, &project.annotation, &options)?
    } else {
        project.image.to_rgba8()
    };
    if layers.residuals {
        for vector in &project.annotation.diagnostics.residual_vectors {
            draw_line(
                &mut image,
                vector.from_px,
                vector.to_px,
                Rgba([255, 64, 64, 220]),
            );
        }
    }
    if layers.matches {
        draw_matches(&mut image, &project.annotation);
    }
    if layers.catalog {
        for star in &project.annotation.stars.catalog {
            if let Some(position) = star.projected_position_px {
                draw_cross(&mut image, position, Rgba([255, 190, 64, 240]));
            }
        }
    }
    if layers.detected {
        for star in &project.annotation.stars.detected {
            draw_circle(&mut image, star.position_px, 3, Rgba([64, 220, 120, 240]));
        }
    }
    image.save(output_path)?;
    Ok(())
}

fn draw_matches(image: &mut RgbaImage, annotation: &AnnotationDocument) {
    for star_match in &annotation.stars.matches {
        let Some(detected) = annotation
            .stars
            .detected
            .iter()
            .find(|star| star.id == star_match.detected_id)
        else {
            continue;
        };
        let Some(projected_catalog) = annotation
            .stars
            .catalog
            .iter()
            .find(|star| star.id == star_match.catalog_id)
            .and_then(|star| star.projected_position_px)
        else {
            continue;
        };
        draw_line(
            image,
            projected_catalog,
            detected.position_px,
            Rgba([92, 160, 255, 220]),
        );
    }
}

fn resolve_image_path(
    args: &ViewerArgs,
    annotation: &AnnotationDocument,
) -> Result<PathBuf, ViewerError> {
    if let Some(image_path) = &args.image_path {
        return Ok(image_path.clone());
    }
    let render_image_path = annotation
        .image
        .render_image_path
        .as_deref()
        .ok_or(ViewerError::MissingImagePath)?;
    let path = PathBuf::from(render_image_path);
    if path.is_absolute() {
        return Ok(path);
    }
    let annotation_dir = args.annotation_path.parent().unwrap_or(Path::new("."));
    Ok(annotation_dir.join(path))
}

fn tps_status(annotation: &AnnotationDocument, messages: &[String]) -> String {
    if let Some(correction) = &annotation.projection.residual_correction {
        if correction.enabled && correction.model == "thin_plate_spline" {
            return "fitted".to_string();
        }
    }
    if let Some(skipped) = messages
        .iter()
        .find(|message| message.starts_with("tps: skipped reason="))
    {
        return skipped
            .strip_prefix("tps: skipped reason=")
            .map(|reason| format!("skipped: {reason}"))
            .unwrap_or_else(|| "skipped".to_string());
    }
    if messages.iter().any(|message| message == "tps: disabled") {
        return "disabled".to_string();
    }
    "unknown".to_string()
}

fn centroid_order(messages: &[String]) -> String {
    messages
        .iter()
        .find_map(|message| message.strip_prefix("star_matching: centroid_order="))
        .unwrap_or("unknown")
        .to_string()
}

fn draw_cross(image: &mut RgbaImage, point: PointPx, color: Rgba<u8>) {
    let x = point.x.round() as i32;
    let y = point.y.round() as i32;
    draw_line_i32(image, x - 4, y, x + 4, y, color);
    draw_line_i32(image, x, y - 4, x, y + 4, color);
}

fn draw_circle(image: &mut RgbaImage, point: PointPx, radius: i32, color: Rgba<u8>) {
    let cx = point.x.round() as i32;
    let cy = point.y.round() as i32;
    for y in (cy - radius)..=(cy + radius) {
        for x in (cx - radius)..=(cx + radius) {
            let dx = x - cx;
            let dy = y - cy;
            if dx * dx + dy * dy <= radius * radius {
                put_pixel_checked(image, x, y, color);
            }
        }
    }
}

fn draw_line(image: &mut RgbaImage, from: PointPx, to: PointPx, color: Rgba<u8>) {
    draw_line_i32(
        image,
        from.x.round() as i32,
        from.y.round() as i32,
        to.x.round() as i32,
        to.y.round() as i32,
        color,
    );
}

fn draw_line_i32(
    image: &mut RgbaImage,
    mut x0: i32,
    mut y0: i32,
    x1: i32,
    y1: i32,
    color: Rgba<u8>,
) {
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        put_pixel_checked(image, x0, y0, color);
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
}

fn put_pixel_checked(image: &mut RgbaImage, x: i32, y: i32, color: Rgba<u8>) {
    if x < 0 || y < 0 {
        return;
    }
    let (x, y) = (x as u32, y as u32);
    if x < image.width() && y < image.height() {
        image.put_pixel(x, y, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{GenericImageView, Rgba, RgbaImage};
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    const MINIMAL_FIXTURE: &str =
        include_str!("../../../examples/fixtures/minimal_annotation.json");

    #[test]
    fn parse_args_accepts_annotation_and_optional_image() {
        let args = ViewerArgs::parse([
            "--image".to_string(),
            "input.jpg".to_string(),
            "--annotation".to_string(),
            "annotation.json".to_string(),
        ])
        .unwrap();

        assert_eq!(args.image_path, Some(PathBuf::from("input.jpg")));
        assert_eq!(args.annotation_path, PathBuf::from("annotation.json"));
    }

    #[test]
    fn load_project_infers_relative_image_from_annotation() {
        let temp_dir = temp_test_dir();
        let image_path = temp_dir.join("input.png");
        let annotation_path = temp_dir.join("annotation.json");
        RgbaImage::from_pixel(1000, 667, Rgba([0, 0, 0, 255]))
            .save(&image_path)
            .unwrap();
        write_fixture_with_render_image_path(&annotation_path, "input.png");

        let project = load_project(ViewerArgs {
            image_path: None,
            annotation_path,
        })
        .unwrap();

        assert_eq!(project.image_path, image_path);
        assert_eq!(project.summary.image_size, (1000, 667));
        fs::remove_dir_all(temp_dir).unwrap();
    }

    #[test]
    fn diagnostics_summary_extracts_tps_status_and_counts() {
        let mut value: serde_json::Value = serde_json::from_str(MINIMAL_FIXTURE).unwrap();
        value["stars"]["detected"] = serde_json::json!([{
            "id": "detected-1",
            "position_px": {"x": 10.0, "y": 20.0},
            "brightness": null
        }]);
        value["diagnostics"]["residual_vectors"] = serde_json::json!([{
            "catalog_id": "hip-1",
            "from_px": {"x": 11.0, "y": 21.0},
            "to_px": {"x": 10.0, "y": 20.0},
            "used_for_fit": true
        }]);
        value["quality"]["rms_before_tps_px"] = serde_json::json!(26.0);
        value["quality"]["rms_after_tps_px"] = serde_json::json!(0.5);
        value["quality"]["max_residual_px"] = serde_json::json!(40.0);
        value["projection"]["residual_correction"]["enabled"] = serde_json::json!(true);
        value["projection"]["residual_correction"]["model"] =
            serde_json::json!("thin_plate_spline");
        value["diagnostics"]["solver_messages"] = serde_json::json!([
            "star_matching: centroid_order=yx",
            "tps: fitted control_points=12 rms_before_px=26 rms_after_px=0.5"
        ]);
        let annotation: annotation_schema::AnnotationDocument =
            serde_json::from_value(value).unwrap();

        let summary = DiagnosticsSummary::from_annotation(&annotation);

        assert_eq!(summary.matched_stars, 1);
        assert_eq!(summary.residual_vectors, 1);
        assert_eq!(summary.tps_status, "fitted");
        assert_eq!(summary.centroid_order, "yx");
        assert_eq!(summary.rms_before_tps_px, Some(26.0));
        assert_eq!(summary.rms_after_tps_px, Some(0.5));
        assert_eq!(summary.max_residual_px, Some(40.0));
    }

    #[test]
    fn export_paths_are_beside_annotation() {
        let paths = default_export_paths(Path::new("/tmp/sample/annotation.json"));

        assert_eq!(
            paths.composite,
            PathBuf::from("/tmp/sample/gpui-composite.png")
        );
        assert_eq!(paths.overlay, PathBuf::from("/tmp/sample/gpui-overlay.png"));
    }

    #[test]
    fn preview_paths_include_generation_to_force_image_reload() {
        assert_eq!(
            preview_path_for_annotation(Path::new("/tmp/sample/annotation.json"), 7),
            PathBuf::from("/tmp/sample/gpui-preview-000007.png")
        );
    }

    #[test]
    fn preview_and_exports_write_pngs_for_fixture() {
        let temp_dir = temp_test_dir();
        let image_path = temp_dir.join("input.png");
        let annotation_path = temp_dir.join("annotation.json");
        let preview_path = temp_dir.join("preview.png");
        RgbaImage::from_pixel(1000, 667, Rgba([0, 0, 0, 255]))
            .save(&image_path)
            .unwrap();
        fs::write(&annotation_path, MINIMAL_FIXTURE).unwrap();
        let project = load_project(ViewerArgs {
            image_path: Some(image_path),
            annotation_path: annotation_path.clone(),
        })
        .unwrap();

        render_preview_png(&project, &LayerState::default(), &preview_path).unwrap();
        let exports = export_outputs(&project).unwrap();

        assert_eq!(
            image::open(&preview_path).unwrap().dimensions(),
            (1000, 667)
        );
        assert_eq!(
            image::open(&exports.composite).unwrap().dimensions(),
            (1000, 667)
        );
        assert_eq!(
            image::open(&exports.overlay).unwrap().dimensions(),
            (1000, 667)
        );
        fs::remove_dir_all(temp_dir).unwrap();
    }

    #[test]
    fn preview_can_render_match_lines_without_other_debug_layers() {
        let temp_dir = temp_test_dir();
        let image_path = temp_dir.join("input.png");
        let annotation_path = temp_dir.join("annotation.json");
        let preview_path = temp_dir.join("matches.png");
        RgbaImage::from_pixel(1000, 667, Rgba([0, 0, 0, 255]))
            .save(&image_path)
            .unwrap();
        fs::write(&annotation_path, MINIMAL_FIXTURE).unwrap();
        let project = load_project(ViewerArgs {
            image_path: Some(image_path),
            annotation_path,
        })
        .unwrap();

        let layers = LayerState {
            lines: false,
            detected: false,
            catalog: false,
            matches: true,
            residuals: false,
        };
        render_preview_png(&project, &layers, &preview_path).unwrap();

        let preview = image::open(&preview_path).unwrap().to_rgba8();
        assert!(preview.pixels().any(|pixel| pixel.0 != [0, 0, 0, 255]));
        fs::remove_dir_all(temp_dir).unwrap();
    }

    fn temp_test_dir() -> PathBuf {
        let temp_dir = std::env::temp_dir().join(format!(
            "constellation-lines-app-gpui-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&temp_dir).unwrap();
        temp_dir
    }

    fn write_fixture_with_render_image_path(annotation_path: &Path, image_path: &str) {
        let mut value: serde_json::Value = serde_json::from_str(MINIMAL_FIXTURE).unwrap();
        value["image"]["render_image_path"] = serde_json::json!(image_path);
        fs::write(
            annotation_path,
            serde_json::to_string_pretty(&value).unwrap(),
        )
        .unwrap();
    }
}
