use annotation_schema::{AnnotationDocument, PointPx};
use image::{DynamicImage, GenericImageView, Rgba, RgbaImage};
use render_core::{render_composite, render_overlay};
pub use render_core::{RenderOptions, RenderStyle};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

const MAX_CENTER_CROP_ADAPT_DELTA_PX: u32 = 64;

#[derive(Debug, Error)]
pub enum ViewerError {
    #[error("usage: app_gpui [--image <path>] [--annotation <path>] [--output-dir <path>]")]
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
    #[error("match index {index} is out of range for {len} matches")]
    MatchIndexOutOfRange { index: usize, len: usize },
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
    pub output_dir: Option<PathBuf>,
}

impl ViewerArgs {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, ViewerError> {
        let mut image_path = None;
        let mut annotation_path = None;
        let mut output_dir = None;
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--image" => image_path = args.next().map(PathBuf::from),
                "--annotation" => annotation_path = args.next().map(PathBuf::from),
                "--output-dir" => output_dir = args.next().map(PathBuf::from),
                _ => return Err(ViewerError::Usage),
            }
        }
        Ok(Self {
            image_path,
            annotation_path: annotation_path.ok_or(ViewerError::Usage)?,
            output_dir,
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
    pub output_dir: PathBuf,
    pub image: DynamicImage,
    pub annotation: AnnotationDocument,
    pub summary: DiagnosticsSummary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportPaths {
    pub composite: PathBuf,
    pub overlay: PathBuf,
    pub style: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewerStyle {
    pub line_rgb: [u8; 3],
    pub line_opacity: f32,
    pub line_width_px: f32,
}

impl Default for ViewerStyle {
    fn default() -> Self {
        let style = RenderStyle::default();
        Self {
            line_rgb: style.line_rgb,
            line_opacity: style.line_opacity,
            line_width_px: style.line_width_px,
        }
    }
}

impl ViewerStyle {
    pub fn to_render_options(self) -> RenderOptions {
        RenderOptions {
            style: RenderStyle {
                line_rgb: self.line_rgb,
                line_opacity: self.line_opacity,
                line_width_px: self.line_width_px,
            },
        }
    }

    pub fn with_line_width_delta(self, delta: f32) -> Self {
        Self {
            line_width_px: (self.line_width_px + delta).clamp(0.5, 8.0),
            ..self
        }
    }

    pub fn with_line_opacity_delta(self, delta: f32) -> Self {
        Self {
            line_opacity: (self.line_opacity + delta).clamp(0.05, 1.0),
            ..self
        }
    }

    pub fn with_color(self, line_rgb: [u8; 3]) -> Self {
        Self { line_rgb, ..self }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatchSummary {
    pub index: usize,
    pub total: usize,
    pub detected_id: String,
    pub catalog_id: String,
    pub used_for_fit: bool,
    pub residual_length_px: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatchEditSummary {
    pub active_matches: usize,
    pub total_matches: usize,
    pub active_residual_vectors: usize,
    pub rms_before_tps_px: Option<f64>,
    pub max_residual_px: Option<f64>,
    pub tps_stale: bool,
}

pub fn load_project(args: ViewerArgs) -> Result<ViewerProject, ViewerError> {
    if !args.annotation_path.exists() {
        return Err(ViewerError::AnnotationDoesNotExist(args.annotation_path));
    }
    let annotation_text = fs::read_to_string(&args.annotation_path)?;
    let annotation: AnnotationDocument = serde_json::from_str(&annotation_text)?;
    annotation.validate_basic()?;
    let image_path = resolve_image_path(&args, &annotation)?;
    let image = load_render_image_for_annotation(&image_path, &annotation)?;
    let output_dir = args.output_dir.clone().unwrap_or_else(|| {
        args.annotation_path
            .parent()
            .unwrap_or(Path::new("."))
            .to_path_buf()
    });
    let summary = DiagnosticsSummary::from_annotation(&annotation);
    Ok(ViewerProject {
        image_path,
        annotation_path: args.annotation_path,
        output_dir,
        image,
        annotation,
        summary,
    })
}

pub fn replace_project_image(
    project: &mut ViewerProject,
    image_path: PathBuf,
) -> Result<(), ViewerError> {
    if !image_path.exists() {
        return Err(ViewerError::ImageDoesNotExist(image_path));
    }
    let image = image::open(&image_path)?;
    let (actual_width, actual_height) = image.dimensions();
    if actual_width != project.annotation.image.width_px
        || actual_height != project.annotation.image.height_px
    {
        let adjustment = CenterCropAdjustment::from_dimensions(
            project.annotation.image.width_px,
            project.annotation.image.height_px,
            actual_width,
            actual_height,
        )
        .ok_or(ViewerError::DimensionMismatch {
            expected_width: project.annotation.image.width_px,
            expected_height: project.annotation.image.height_px,
            actual_width,
            actual_height,
        })?;
        apply_center_crop_adjustment(&mut project.annotation, &image_path, adjustment);
        project.summary = DiagnosticsSummary::from_annotation(&project.annotation);
    }
    project.image_path = image_path;
    project.image = image;
    Ok(())
}

pub fn load_render_image_for_annotation(
    image_path: &Path,
    annotation: &AnnotationDocument,
) -> Result<DynamicImage, ViewerError> {
    if !image_path.exists() {
        return Err(ViewerError::ImageDoesNotExist(image_path.to_path_buf()));
    }
    let image = image::open(image_path)?;
    let (actual_width, actual_height) = image.dimensions();
    if actual_width != annotation.image.width_px || actual_height != annotation.image.height_px {
        return Err(ViewerError::DimensionMismatch {
            expected_width: annotation.image.width_px,
            expected_height: annotation.image.height_px,
            actual_width,
            actual_height,
        });
    }
    Ok(image)
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct CenterCropAdjustment {
    new_width_px: u32,
    new_height_px: u32,
    offset_x_px: f64,
    offset_y_px: f64,
}

impl CenterCropAdjustment {
    fn from_dimensions(
        old_width_px: u32,
        old_height_px: u32,
        new_width_px: u32,
        new_height_px: u32,
    ) -> Option<Self> {
        if new_width_px > old_width_px || new_height_px > old_height_px {
            return None;
        }
        let delta_width = old_width_px - new_width_px;
        let delta_height = old_height_px - new_height_px;
        if delta_width > MAX_CENTER_CROP_ADAPT_DELTA_PX
            || delta_height > MAX_CENTER_CROP_ADAPT_DELTA_PX
            || !delta_width.is_multiple_of(2)
            || !delta_height.is_multiple_of(2)
        {
            return None;
        }
        Some(Self {
            new_width_px,
            new_height_px,
            offset_x_px: f64::from(delta_width / 2),
            offset_y_px: f64::from(delta_height / 2),
        })
    }
}

fn apply_center_crop_adjustment(
    annotation: &mut AnnotationDocument,
    image_path: &Path,
    adjustment: CenterCropAdjustment,
) {
    annotation.image.width_px = adjustment.new_width_px;
    annotation.image.height_px = adjustment.new_height_px;
    annotation.image.render_image_path = Some(image_path.display().to_string());
    annotation.source_geometry.render_image_path = Some(image_path.display().to_string());
    shift_point(&mut annotation.projection.center_px, adjustment);
    for line in &mut annotation.constellations.lines {
        for point in &mut line.points_px {
            shift_point(point, adjustment);
        }
    }
    for star in &mut annotation.stars.detected {
        shift_point(&mut star.position_px, adjustment);
    }
    for star in &mut annotation.stars.catalog {
        if let Some(point) = &mut star.projected_position_px {
            shift_point(point, adjustment);
        }
    }
    for vector in &mut annotation.diagnostics.residual_vectors {
        shift_point(&mut vector.from_px, adjustment);
        shift_point(&mut vector.to_px, adjustment);
    }
    if let Some(control_points) = &mut annotation.diagnostics.tps_control_points {
        for point in control_points {
            shift_json_point(point, "source_px", adjustment);
            shift_json_point(point, "target_px", adjustment);
            shift_json_point(point, "predicted_px", adjustment);
            shift_json_point(point, "observed_px", adjustment);
        }
    }
    let messages = annotation
        .diagnostics
        .solver_messages
        .get_or_insert_with(Vec::new);
    messages.push(format!(
        "gpui: centered_crop_adapted old_to_new offset_x_px={} offset_y_px={} width={} height={}",
        adjustment.offset_x_px,
        adjustment.offset_y_px,
        adjustment.new_width_px,
        adjustment.new_height_px
    ));
}

fn shift_point(point: &mut PointPx, adjustment: CenterCropAdjustment) {
    point.x -= adjustment.offset_x_px;
    point.y -= adjustment.offset_y_px;
}

fn shift_json_point(value: &mut serde_json::Value, key: &str, adjustment: CenterCropAdjustment) {
    let Some(point) = value
        .get_mut(key)
        .and_then(serde_json::Value::as_object_mut)
    else {
        return;
    };
    for (coordinate, offset) in [("x", adjustment.offset_x_px), ("y", adjustment.offset_y_px)] {
        if let Some(number) = point
            .get(coordinate)
            .and_then(serde_json::Value::as_f64)
            .map(|number| number - offset)
        {
            point.insert(coordinate.to_string(), serde_json::json!(number));
        }
    }
}

pub fn default_export_paths(output_dir: &Path) -> ExportPaths {
    ExportPaths {
        composite: output_dir.join("gpui-composite.png"),
        overlay: output_dir.join("gpui-overlay.png"),
        style: output_dir.join("gpui-style.json"),
    }
}

pub fn preview_path_for_annotation(annotation_path: &Path, generation: u64) -> PathBuf {
    let dir = annotation_path.parent().unwrap_or(Path::new("."));
    dir.join(format!("gpui-preview-{generation:06}.png"))
}

pub fn match_summary(annotation: &AnnotationDocument, index: usize) -> Option<MatchSummary> {
    let star_match = annotation.stars.matches.get(index)?;
    let residual_length_px = star_match
        .residual_px
        .map(|residual| residual_length_px(residual.dx, residual.dy))
        .filter(|value| value.is_finite());
    Some(MatchSummary {
        index,
        total: annotation.stars.matches.len(),
        detected_id: star_match.detected_id.clone(),
        catalog_id: star_match.catalog_id.clone(),
        used_for_fit: star_match.used_for_fit,
        residual_length_px,
    })
}

pub fn toggle_match_used_for_fit(
    annotation: &mut AnnotationDocument,
    index: usize,
) -> Result<MatchEditSummary, ViewerError> {
    let len = annotation.stars.matches.len();
    let star_match = annotation
        .stars
        .matches
        .get_mut(index)
        .ok_or(ViewerError::MatchIndexOutOfRange { index, len })?;
    star_match.used_for_fit = !star_match.used_for_fit;
    Ok(recompute_match_diagnostics(annotation))
}

pub fn recompute_match_diagnostics(annotation: &mut AnnotationDocument) -> MatchEditSummary {
    let usage_by_catalog_id: HashMap<String, bool> = annotation
        .stars
        .matches
        .iter()
        .map(|star_match| (star_match.catalog_id.clone(), star_match.used_for_fit))
        .collect();
    for vector in &mut annotation.diagnostics.residual_vectors {
        if let Some(used_for_fit) = usage_by_catalog_id.get(&vector.catalog_id) {
            vector.used_for_fit = *used_for_fit;
        }
    }

    let active_lengths: Vec<f64> = annotation
        .stars
        .matches
        .iter()
        .filter(|star_match| star_match.used_for_fit)
        .filter_map(|star_match| star_match.residual_px)
        .map(|residual| residual_length_px(residual.dx, residual.dy))
        .filter(|value| value.is_finite())
        .collect();
    annotation.quality.rms_before_tps_px = rms(&active_lengths);
    annotation.quality.max_residual_px = active_lengths.iter().copied().reduce(f64::max);
    annotation.quality.rms_after_tps_px = None;
    if let Some(correction) = &mut annotation.projection.residual_correction {
        correction.enabled = false;
    }

    let summary = MatchEditSummary {
        active_matches: annotation
            .stars
            .matches
            .iter()
            .filter(|star_match| star_match.used_for_fit)
            .count(),
        total_matches: annotation.stars.matches.len(),
        active_residual_vectors: annotation
            .diagnostics
            .residual_vectors
            .iter()
            .filter(|vector| vector.used_for_fit)
            .count(),
        rms_before_tps_px: annotation.quality.rms_before_tps_px,
        max_residual_px: annotation.quality.max_residual_px,
        tps_stale: true,
    };
    replace_match_editor_message(annotation, &summary);
    summary
}

pub fn save_annotation_atomic(project: &ViewerProject) -> Result<(), ViewerError> {
    project.annotation.validate_basic()?;
    let annotation_path = &project.annotation_path;
    let dir = annotation_path.parent().unwrap_or(Path::new("."));
    let file_name = annotation_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("annotation.json");
    let temp_path = dir.join(format!(".{file_name}.tmp.{}", std::process::id()));
    let json = serde_json::to_string_pretty(&project.annotation)?;
    fs::write(&temp_path, json)?;
    fs::rename(temp_path, annotation_path)?;
    Ok(())
}

pub fn export_outputs(
    project: &ViewerProject,
    style: ViewerStyle,
) -> Result<ExportPaths, ViewerError> {
    fs::create_dir_all(&project.output_dir)?;
    let paths = default_export_paths(&project.output_dir);
    let options = style.to_render_options();
    let composite = render_composite(&project.image, &project.annotation, &options)?;
    let overlay = render_overlay(
        project.annotation.image.width_px,
        project.annotation.image.height_px,
        &project.annotation,
        &options,
    )?;
    composite.save(&paths.composite)?;
    overlay.save(&paths.overlay)?;
    save_style_atomic(&paths.style, style)?;
    Ok(paths)
}

pub fn save_style_atomic(path: &Path, style: ViewerStyle) -> Result<(), ViewerError> {
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("gpui-style.json");
    let temp_path = dir.join(format!(".{file_name}.tmp.{}", std::process::id()));
    let json = serde_json::json!({
        "line_rgb": style.line_rgb,
        "line_opacity": rounded_style_value(style.line_opacity),
        "line_width_px": rounded_style_value(style.line_width_px),
    });
    fs::write(&temp_path, serde_json::to_string_pretty(&json)?)?;
    fs::rename(temp_path, path)?;
    Ok(())
}

pub fn render_preview_png(
    project: &ViewerProject,
    layers: &LayerState,
    style: ViewerStyle,
    output_path: &Path,
) -> Result<(), ViewerError> {
    let options = style.to_render_options();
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

fn replace_match_editor_message(annotation: &mut AnnotationDocument, summary: &MatchEditSummary) {
    let message = format!(
        "match_editor: updated used_for_fit active={} total={} tps_stale={}",
        summary.active_matches, summary.total_matches, summary.tps_stale
    );
    let messages = annotation
        .diagnostics
        .solver_messages
        .get_or_insert_with(Vec::new);
    messages.retain(|message| !message.starts_with("match_editor: updated used_for_fit"));
    messages.push(message);
}

fn residual_length_px(dx: f64, dy: f64) -> f64 {
    (dx * dx + dy * dy).sqrt()
}

fn rms(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    Some((values.iter().map(|value| value * value).sum::<f64>() / values.len() as f64).sqrt())
}

fn rounded_style_value(value: f32) -> f64 {
    ((value as f64) * 1000.0).round() / 1000.0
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
            "--output-dir".to_string(),
            "out".to_string(),
        ])
        .unwrap();

        assert_eq!(args.image_path, Some(PathBuf::from("input.jpg")));
        assert_eq!(args.annotation_path, PathBuf::from("annotation.json"));
        assert_eq!(args.output_dir, Some(PathBuf::from("out")));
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
            output_dir: None,
        })
        .unwrap();

        assert_eq!(project.image_path, image_path);
        assert_eq!(project.output_dir, temp_dir);
        assert_eq!(project.summary.image_size, (1000, 667));
        fs::remove_dir_all(temp_dir).unwrap();
    }

    #[test]
    fn replace_project_image_updates_background_without_changing_annotation() {
        let temp_dir = temp_test_dir();
        let first_image_path = temp_dir.join("input-a.png");
        let second_image_path = temp_dir.join("input-b.png");
        let annotation_path = temp_dir.join("annotation.json");
        RgbaImage::from_pixel(1000, 667, Rgba([0, 0, 0, 255]))
            .save(&first_image_path)
            .unwrap();
        RgbaImage::from_pixel(1000, 667, Rgba([20, 30, 40, 255]))
            .save(&second_image_path)
            .unwrap();
        fs::write(&annotation_path, MINIMAL_FIXTURE).unwrap();
        let mut project = load_project(ViewerArgs {
            image_path: Some(first_image_path.clone()),
            annotation_path,
            output_dir: None,
        })
        .unwrap();

        replace_project_image(&mut project, second_image_path.clone()).unwrap();

        assert_eq!(project.image_path, second_image_path);
        assert_eq!(project.image.dimensions(), (1000, 667));
        assert_eq!(project.annotation.image.width_px, 1000);
        assert_eq!(project.annotation.image.height_px, 667);
        fs::remove_dir_all(temp_dir).unwrap();
    }

    #[test]
    fn replace_project_image_adapts_small_center_crop() {
        let temp_dir = temp_test_dir();
        let first_image_path = temp_dir.join("input-a.png");
        let cropped_image_path = temp_dir.join("input-cropped.png");
        let annotation_path = temp_dir.join("annotation.json");
        RgbaImage::from_pixel(1000, 667, Rgba([0, 0, 0, 255]))
            .save(&first_image_path)
            .unwrap();
        RgbaImage::from_pixel(992, 659, Rgba([20, 30, 40, 255]))
            .save(&cropped_image_path)
            .unwrap();
        fs::write(&annotation_path, MINIMAL_FIXTURE).unwrap();
        let mut project = load_project(ViewerArgs {
            image_path: Some(first_image_path),
            annotation_path,
            output_dir: None,
        })
        .unwrap();

        replace_project_image(&mut project, cropped_image_path.clone()).unwrap();

        assert_eq!(project.image_path, cropped_image_path);
        assert_eq!(project.image.dimensions(), (992, 659));
        assert_eq!(project.annotation.image.width_px, 992);
        assert_eq!(project.annotation.image.height_px, 659);
        assert_eq!(project.annotation.projection.center_px.x, 495.5);
        assert_eq!(project.annotation.projection.center_px.y, 329.0);
        assert_eq!(
            project.annotation.constellations.lines[0].points_px[0],
            PointPx { x: 396.0, y: 276.0 }
        );
        assert!(project
            .annotation
            .diagnostics
            .solver_messages
            .as_ref()
            .unwrap()
            .iter()
            .any(|message| message.starts_with("gpui: centered_crop_adapted ")));
        fs::remove_dir_all(temp_dir).unwrap();
    }

    #[test]
    fn replace_project_image_rejects_dimension_mismatch() {
        let temp_dir = temp_test_dir();
        let first_image_path = temp_dir.join("input-a.png");
        let wrong_image_path = temp_dir.join("wrong.png");
        let annotation_path = temp_dir.join("annotation.json");
        RgbaImage::from_pixel(1000, 667, Rgba([0, 0, 0, 255]))
            .save(&first_image_path)
            .unwrap();
        RgbaImage::from_pixel(991, 667, Rgba([20, 30, 40, 255]))
            .save(&wrong_image_path)
            .unwrap();
        fs::write(&annotation_path, MINIMAL_FIXTURE).unwrap();
        let mut project = load_project(ViewerArgs {
            image_path: Some(first_image_path.clone()),
            annotation_path,
            output_dir: None,
        })
        .unwrap();

        let error = replace_project_image(&mut project, wrong_image_path).unwrap_err();

        assert_eq!(project.image_path, first_image_path);
        assert_eq!(
            error.to_string(),
            "image dimensions do not match annotation: expected 1000x667, got 991x667"
        );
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
        let paths = default_export_paths(Path::new("/tmp/sample"));

        assert_eq!(
            paths.composite,
            PathBuf::from("/tmp/sample/gpui-composite.png")
        );
        assert_eq!(paths.overlay, PathBuf::from("/tmp/sample/gpui-overlay.png"));
        assert_eq!(paths.style, PathBuf::from("/tmp/sample/gpui-style.json"));
    }

    #[test]
    fn preview_paths_include_generation_to_force_image_reload() {
        assert_eq!(
            preview_path_for_annotation(Path::new("/tmp/sample/annotation.json"), 7),
            PathBuf::from("/tmp/sample/gpui-preview-000007.png")
        );
    }

    #[test]
    fn viewer_style_clamps_width_and_opacity() {
        let style = ViewerStyle::default()
            .with_line_width_delta(100.0)
            .with_line_opacity_delta(-100.0)
            .with_color([64, 220, 255]);

        assert_eq!(style.line_width_px, 8.0);
        assert_eq!(style.line_opacity, 0.05);
        assert_eq!(style.line_rgb, [64, 220, 255]);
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
            output_dir: None,
        })
        .unwrap();

        render_preview_png(
            &project,
            &LayerState::default(),
            ViewerStyle::default(),
            &preview_path,
        )
        .unwrap();
        let exports = export_outputs(&project, ViewerStyle::default()).unwrap();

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
        let style_json: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&exports.style).unwrap()).unwrap();
        assert_eq!(style_json["line_rgb"], serde_json::json!([255, 255, 255]));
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
            output_dir: None,
        })
        .unwrap();

        let layers = LayerState {
            lines: false,
            detected: false,
            catalog: false,
            matches: true,
            residuals: false,
        };
        render_preview_png(&project, &layers, ViewerStyle::default(), &preview_path).unwrap();

        let preview = image::open(&preview_path).unwrap().to_rgba8();
        assert!(preview.pixels().any(|pixel| pixel.0 != [0, 0, 0, 255]));
        fs::remove_dir_all(temp_dir).unwrap();
    }

    #[test]
    fn export_outputs_honors_custom_output_dir() {
        let temp_dir = temp_test_dir();
        let output_dir = temp_dir.join("exports");
        let image_path = temp_dir.join("input.png");
        let annotation_path = temp_dir.join("annotation.json");
        RgbaImage::from_pixel(1000, 667, Rgba([0, 0, 0, 255]))
            .save(&image_path)
            .unwrap();
        fs::write(&annotation_path, MINIMAL_FIXTURE).unwrap();
        let project = load_project(ViewerArgs {
            image_path: Some(image_path),
            annotation_path,
            output_dir: Some(output_dir.clone()),
        })
        .unwrap();

        let exports = export_outputs(
            &project,
            ViewerStyle::default()
                .with_line_width_delta(1.0)
                .with_line_opacity_delta(0.1),
        )
        .unwrap();

        assert_eq!(exports.composite, output_dir.join("gpui-composite.png"));
        assert_eq!(exports.overlay, output_dir.join("gpui-overlay.png"));
        assert_eq!(exports.style, output_dir.join("gpui-style.json"));
        let style_json: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(exports.style).unwrap()).unwrap();
        assert_eq!(style_json["line_width_px"], serde_json::json!(3.0));
        assert_eq!(style_json["line_opacity"], serde_json::json!(0.9));
        fs::remove_dir_all(temp_dir).unwrap();
    }

    #[test]
    fn match_summary_reports_selected_match_details() {
        let annotation: AnnotationDocument = serde_json::from_str(MINIMAL_FIXTURE).unwrap();

        let summary = match_summary(&annotation, 0).unwrap();

        assert_eq!(summary.index, 0);
        assert_eq!(summary.total, 1);
        assert_eq!(summary.detected_id, "detected-1");
        assert_eq!(summary.catalog_id, "hip-1");
        assert!(summary.used_for_fit);
        assert_eq!(summary.residual_length_px, Some(2.5));
        assert_eq!(match_summary(&annotation, 1), None);
    }

    #[test]
    fn toggling_match_recomputes_metrics_and_syncs_residual_vectors() {
        let mut annotation = annotation_with_two_matches();

        let summary = toggle_match_used_for_fit(&mut annotation, 0).unwrap();

        assert!(!annotation.stars.matches[0].used_for_fit);
        assert!(annotation.stars.matches[1].used_for_fit);
        assert!(!annotation.diagnostics.residual_vectors[0].used_for_fit);
        assert!(annotation.diagnostics.residual_vectors[1].used_for_fit);
        assert_eq!(summary.active_matches, 1);
        assert_eq!(summary.total_matches, 2);
        assert_eq!(summary.active_residual_vectors, 1);
        assert_eq!(summary.rms_before_tps_px, Some(5.0));
        assert_eq!(summary.max_residual_px, Some(5.0));
        assert_eq!(annotation.quality.rms_before_tps_px, Some(5.0));
        assert_eq!(annotation.quality.max_residual_px, Some(5.0));
    }

    #[test]
    fn toggling_match_invalidates_stale_tps_and_records_message() {
        let mut annotation = annotation_with_two_matches();
        annotation.quality.rms_after_tps_px = Some(0.25);
        annotation
            .projection
            .residual_correction
            .as_mut()
            .unwrap()
            .enabled = true;

        let summary = toggle_match_used_for_fit(&mut annotation, 0).unwrap();

        assert!(summary.tps_stale);
        assert_eq!(annotation.quality.rms_after_tps_px, None);
        assert!(
            !annotation
                .projection
                .residual_correction
                .as_ref()
                .unwrap()
                .enabled
        );
        assert!(annotation
            .diagnostics
            .solver_messages
            .as_ref()
            .unwrap()
            .iter()
            .any(|message| message
                == "match_editor: updated used_for_fit active=1 total=2 tps_stale=true"));
    }

    #[test]
    fn toggling_invalid_match_returns_clear_error() {
        let mut annotation: AnnotationDocument = serde_json::from_str(MINIMAL_FIXTURE).unwrap();

        let error = toggle_match_used_for_fit(&mut annotation, 99).unwrap_err();

        assert_eq!(
            error.to_string(),
            "match index 99 is out of range for 1 matches"
        );
    }

    #[test]
    fn save_annotation_atomic_writes_schema_valid_json() {
        let temp_dir = temp_test_dir();
        let image_path = temp_dir.join("input.png");
        let annotation_path = temp_dir.join("annotation.json");
        RgbaImage::from_pixel(1000, 667, Rgba([0, 0, 0, 255]))
            .save(&image_path)
            .unwrap();
        fs::write(&annotation_path, MINIMAL_FIXTURE).unwrap();
        let mut project = load_project(ViewerArgs {
            image_path: Some(image_path),
            annotation_path: annotation_path.clone(),
            output_dir: None,
        })
        .unwrap();
        toggle_match_used_for_fit(&mut project.annotation, 0).unwrap();

        save_annotation_atomic(&project).unwrap();

        let saved: AnnotationDocument =
            serde_json::from_str(&fs::read_to_string(&annotation_path).unwrap()).unwrap();
        saved.validate_basic().unwrap();
        assert!(!saved.stars.matches[0].used_for_fit);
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

    fn annotation_with_two_matches() -> AnnotationDocument {
        let mut value: serde_json::Value = serde_json::from_str(MINIMAL_FIXTURE).unwrap();
        value["stars"]["detected"] = serde_json::json!([
            {
                "id": "detected-1",
                "position_px": {"x": 510.0, "y": 320.0},
                "brightness": 12345.0
            },
            {
                "id": "detected-2",
                "position_px": {"x": 100.0, "y": 200.0},
                "brightness": 6789.0
            }
        ]);
        value["stars"]["catalog"] = serde_json::json!([
            {
                "id": "hip-1",
                "catalog": "hipparcos",
                "ra_deg": 83.8221,
                "dec_deg": 22.0145,
                "magnitude": 1.2,
                "projected_position_px": {"x": 512.0, "y": 318.5}
            },
            {
                "id": "hip-2",
                "catalog": "hipparcos",
                "ra_deg": 84.0,
                "dec_deg": 23.0,
                "magnitude": 2.0,
                "projected_position_px": {"x": 103.0, "y": 204.0}
            }
        ]);
        value["stars"]["matches"] = serde_json::json!([
            {
                "detected_id": "detected-1",
                "catalog_id": "hip-1",
                "used_for_fit": true,
                "residual_px": {"dx": -2.0, "dy": 1.5}
            },
            {
                "detected_id": "detected-2",
                "catalog_id": "hip-2",
                "used_for_fit": true,
                "residual_px": {"dx": -3.0, "dy": -4.0}
            }
        ]);
        value["diagnostics"]["residual_vectors"] = serde_json::json!([
            {
                "catalog_id": "hip-1",
                "from_px": {"x": 512.0, "y": 318.5},
                "to_px": {"x": 510.0, "y": 320.0},
                "used_for_fit": true
            },
            {
                "catalog_id": "hip-2",
                "from_px": {"x": 103.0, "y": 204.0},
                "to_px": {"x": 100.0, "y": 200.0},
                "used_for_fit": true
            }
        ]);
        serde_json::from_value(value).unwrap()
    }
}
