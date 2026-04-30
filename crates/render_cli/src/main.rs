use annotation_schema::AnnotationDocument;
use render_core::{render_composite, render_overlay, RenderOptions, RenderStyle};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
enum CliError {
    #[error("usage: render_cli render [--image <path>] --annotation <path> --output <path> [--overlay-output <path>] [--line-width-px <value>] [--line-opacity <value>]")]
    Usage,
    #[error("annotation image.render_image_path is missing; pass --image <path>")]
    MissingImagePath,
    #[error("image does not exist: {0}")]
    ImageDoesNotExist(PathBuf),
    #[error("invalid {flag}: expected {expected}, got {actual}")]
    InvalidStyle {
        flag: &'static str,
        expected: &'static str,
        actual: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
struct RenderCommand {
    image_path: Option<PathBuf>,
    annotation_path: PathBuf,
    output_path: PathBuf,
    overlay_output_path: Option<PathBuf>,
    line_width_px: f32,
    line_opacity: f32,
}

fn main() {
    if let Err(error) = run(env::args().skip(1)) {
        eprintln!("render_cli: {error}");
        std::process::exit(1);
    }
}

fn run(args: impl IntoIterator<Item = String>) -> Result<(), Box<dyn std::error::Error>> {
    let command = parse_render_command(args)?;
    let annotation_text = fs::read_to_string(&command.annotation_path)?;
    let annotation: AnnotationDocument = serde_json::from_str(&annotation_text)?;
    annotation.validate_basic()?;
    let image_path = resolve_image_path(&command, &annotation)?;
    if !image_path.exists() {
        return Err(Box::new(CliError::ImageDoesNotExist(image_path)));
    }
    let base = image::open(&image_path)?;
    let options = RenderOptions {
        style: RenderStyle {
            line_rgb: [255, 255, 255],
            line_opacity: command.line_opacity,
            line_width_px: command.line_width_px,
        },
    };
    if let Some(overlay_output_path) = &command.overlay_output_path {
        let overlay = render_overlay(
            annotation.image.width_px,
            annotation.image.height_px,
            &annotation,
            &options,
        )?;
        overlay.save(overlay_output_path)?;
    }
    let rendered = render_composite(&base, &annotation, &options)?;
    rendered.save(&command.output_path)?;
    Ok(())
}

fn parse_render_command(args: impl IntoIterator<Item = String>) -> Result<RenderCommand, CliError> {
    let mut args = args.into_iter();
    if args.next().as_deref() != Some("render") {
        return Err(CliError::Usage);
    }

    let mut image_path = None;
    let mut annotation_path = None;
    let mut output_path = None;
    let mut overlay_output_path = None;
    let mut line_width_px = 2.0;
    let mut line_opacity = 0.8;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--image" => image_path = args.next().map(PathBuf::from),
            "--annotation" => annotation_path = args.next().map(PathBuf::from),
            "--output" => output_path = args.next().map(PathBuf::from),
            "--overlay-output" => overlay_output_path = args.next().map(PathBuf::from),
            "--line-width-px" => {
                let raw = args.next().ok_or(CliError::Usage)?;
                line_width_px = parse_line_width_px(&raw)?;
            }
            "--line-opacity" => {
                let raw = args.next().ok_or(CliError::Usage)?;
                line_opacity = parse_line_opacity(&raw)?;
            }
            _ => return Err(CliError::Usage),
        }
    }

    Ok(RenderCommand {
        image_path,
        annotation_path: annotation_path.ok_or(CliError::Usage)?,
        output_path: output_path.ok_or(CliError::Usage)?,
        overlay_output_path,
        line_width_px,
        line_opacity,
    })
}

fn parse_line_opacity(raw: &str) -> Result<f32, CliError> {
    let value = raw.parse::<f32>().map_err(|_| CliError::InvalidStyle {
        flag: "--line-opacity",
        expected: "finite value in 0.0..=1.0",
        actual: raw.to_string(),
    })?;
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(CliError::InvalidStyle {
            flag: "--line-opacity",
            expected: "finite value in 0.0..=1.0",
            actual: raw.to_string(),
        });
    }
    Ok(value)
}

fn parse_line_width_px(raw: &str) -> Result<f32, CliError> {
    let value = raw.parse::<f32>().map_err(|_| CliError::InvalidStyle {
        flag: "--line-width-px",
        expected: "finite value greater than 0",
        actual: raw.to_string(),
    })?;
    if !value.is_finite() || value <= 0.0 {
        return Err(CliError::InvalidStyle {
            flag: "--line-width-px",
            expected: "finite value greater than 0",
            actual: raw.to_string(),
        });
    }
    Ok(value)
}

fn resolve_image_path(
    command: &RenderCommand,
    annotation: &AnnotationDocument,
) -> Result<PathBuf, CliError> {
    if let Some(image_path) = &command.image_path {
        return Ok(image_path.clone());
    }

    let render_image_path = annotation
        .image
        .render_image_path
        .as_deref()
        .ok_or(CliError::MissingImagePath)?;
    let path = PathBuf::from(render_image_path);
    if path.is_absolute() {
        return Ok(path);
    }
    let annotation_dir = command.annotation_path.parent().unwrap_or(Path::new("."));
    Ok(annotation_dir.join(path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::GenericImageView;
    use image::{Rgba, RgbaImage};
    use std::time::{SystemTime, UNIX_EPOCH};

    const MINIMAL_FIXTURE: &str =
        include_str!("../../../examples/fixtures/minimal_annotation.json");

    #[test]
    fn parse_render_command_accepts_minimal_style_flags() {
        let command = parse_render_command(
            [
                "render",
                "--image",
                "input.jpg",
                "--annotation",
                "annotation.json",
                "--output",
                "output.png",
                "--line-width-px",
                "3.5",
                "--line-opacity",
                "0.6",
            ]
            .into_iter()
            .map(str::to_string),
        )
        .unwrap();

        assert_eq!(command.image_path, Some(PathBuf::from("input.jpg")));
        assert_eq!(command.annotation_path, PathBuf::from("annotation.json"));
        assert_eq!(command.output_path, PathBuf::from("output.png"));
        assert_eq!(command.line_width_px, 3.5);
        assert_eq!(command.line_opacity, 0.6);
    }

    #[test]
    fn render_command_writes_png_output() {
        let temp_dir = std::env::temp_dir().join(format!(
            "constellation-lines-render-cli-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&temp_dir).unwrap();
        let image_path = temp_dir.join("input.png");
        let annotation_path = temp_dir.join("annotation.json");
        let output_path = temp_dir.join("output.png");
        let image = RgbaImage::from_pixel(1000, 667, Rgba([0, 0, 0, 255]));
        image.save(&image_path).unwrap();
        fs::write(&annotation_path, MINIMAL_FIXTURE).unwrap();

        run([
            "render".to_string(),
            "--image".to_string(),
            image_path.display().to_string(),
            "--annotation".to_string(),
            annotation_path.display().to_string(),
            "--output".to_string(),
            output_path.display().to_string(),
        ])
        .unwrap();

        let output = image::open(&output_path).unwrap();
        assert_eq!(output.dimensions(), (1000, 667));
        fs::remove_dir_all(&temp_dir).unwrap();
    }

    #[test]
    fn render_command_infers_image_from_annotation_render_image_path() {
        let temp_dir = temp_test_dir();
        let image_path = temp_dir.join("input.png");
        let annotation_path = temp_dir.join("annotation.json");
        let output_path = temp_dir.join("output.png");
        RgbaImage::from_pixel(1000, 667, Rgba([0, 0, 0, 255]))
            .save(&image_path)
            .unwrap();
        write_fixture_with_render_image_path(&annotation_path, "input.png");

        run([
            "render".to_string(),
            "--annotation".to_string(),
            annotation_path.display().to_string(),
            "--output".to_string(),
            output_path.display().to_string(),
        ])
        .unwrap();

        assert_eq!(image::open(&output_path).unwrap().dimensions(), (1000, 667));
        fs::remove_dir_all(&temp_dir).unwrap();
    }

    #[test]
    fn render_command_writes_overlay_output() {
        let temp_dir = temp_test_dir();
        let image_path = temp_dir.join("input.png");
        let annotation_path = temp_dir.join("annotation.json");
        let output_path = temp_dir.join("output.png");
        let overlay_path = temp_dir.join("overlay.png");
        RgbaImage::from_pixel(1000, 667, Rgba([0, 0, 0, 255]))
            .save(&image_path)
            .unwrap();
        fs::write(&annotation_path, MINIMAL_FIXTURE).unwrap();

        run([
            "render".to_string(),
            "--image".to_string(),
            image_path.display().to_string(),
            "--annotation".to_string(),
            annotation_path.display().to_string(),
            "--output".to_string(),
            output_path.display().to_string(),
            "--overlay-output".to_string(),
            overlay_path.display().to_string(),
        ])
        .unwrap();

        let overlay = image::open(&overlay_path).unwrap().to_rgba8();
        assert_eq!(overlay.dimensions(), (1000, 667));
        assert!(overlay.pixels().any(|pixel| pixel[3] != 0));
        fs::remove_dir_all(&temp_dir).unwrap();
    }

    #[test]
    fn parse_render_command_rejects_invalid_style_args() {
        let opacity_error = parse_render_command(
            [
                "render",
                "--annotation",
                "annotation.json",
                "--output",
                "output.png",
                "--line-opacity",
                "1.5",
            ]
            .into_iter()
            .map(str::to_string),
        )
        .unwrap_err();
        assert_eq!(
            opacity_error.to_string(),
            "invalid --line-opacity: expected finite value in 0.0..=1.0, got 1.5"
        );

        let width_error = parse_render_command(
            [
                "render",
                "--annotation",
                "annotation.json",
                "--output",
                "output.png",
                "--line-width-px",
                "0",
            ]
            .into_iter()
            .map(str::to_string),
        )
        .unwrap_err();
        assert_eq!(
            width_error.to_string(),
            "invalid --line-width-px: expected finite value greater than 0, got 0"
        );
    }

    #[test]
    fn render_command_reports_missing_image_path_clearly() {
        let temp_dir = temp_test_dir();
        let annotation_path = temp_dir.join("annotation.json");
        let output_path = temp_dir.join("output.png");
        let missing_path = temp_dir.join("missing.png");
        fs::write(&annotation_path, MINIMAL_FIXTURE).unwrap();

        let error = run([
            "render".to_string(),
            "--image".to_string(),
            missing_path.display().to_string(),
            "--annotation".to_string(),
            annotation_path.display().to_string(),
            "--output".to_string(),
            output_path.display().to_string(),
        ])
        .unwrap_err();

        assert_eq!(
            error.to_string(),
            format!("image does not exist: {}", missing_path.display())
        );
        fs::remove_dir_all(&temp_dir).unwrap();
    }

    #[test]
    fn render_command_reports_dimension_mismatch_clearly() {
        let temp_dir = temp_test_dir();
        let image_path = temp_dir.join("input.png");
        let annotation_path = temp_dir.join("annotation.json");
        let output_path = temp_dir.join("output.png");
        RgbaImage::from_pixel(10, 10, Rgba([0, 0, 0, 255]))
            .save(&image_path)
            .unwrap();
        fs::write(&annotation_path, MINIMAL_FIXTURE).unwrap();

        let error = run([
            "render".to_string(),
            "--image".to_string(),
            image_path.display().to_string(),
            "--annotation".to_string(),
            annotation_path.display().to_string(),
            "--output".to_string(),
            output_path.display().to_string(),
        ])
        .unwrap_err();

        assert_eq!(
            error.to_string(),
            "image dimensions do not match annotation: expected 1000x667, got 10x10"
        );
        fs::remove_dir_all(&temp_dir).unwrap();
    }

    fn temp_test_dir() -> PathBuf {
        let temp_dir = std::env::temp_dir().join(format!(
            "constellation-lines-render-cli-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&temp_dir).unwrap();
        temp_dir
    }

    fn write_fixture_with_render_image_path(annotation_path: &std::path::Path, image_path: &str) {
        let mut value: serde_json::Value = serde_json::from_str(MINIMAL_FIXTURE).unwrap();
        value["image"]["render_image_path"] = serde_json::json!(image_path);
        fs::write(
            annotation_path,
            serde_json::to_string_pretty(&value).unwrap(),
        )
        .unwrap();
    }
}
