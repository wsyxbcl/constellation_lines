use annotation_schema::AnnotationDocument;
use render_core::{render_composite, RenderOptions, RenderStyle};
use std::env;
use std::fs;
use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
enum CliError {
    #[error("usage: render_cli render --image <path> --annotation <path> --output <path> [--line-width-px <value>] [--line-opacity <value>]")]
    Usage,
}

#[derive(Debug, Clone, PartialEq)]
struct RenderCommand {
    image_path: PathBuf,
    annotation_path: PathBuf,
    output_path: PathBuf,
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
    let base = image::open(&command.image_path)?;
    let rendered = render_composite(
        &base,
        &annotation,
        &RenderOptions {
            style: RenderStyle {
                line_rgb: [255, 255, 255],
                line_opacity: command.line_opacity,
                line_width_px: command.line_width_px,
            },
        },
    )?;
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
    let mut line_width_px = 2.0;
    let mut line_opacity = 0.8;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--image" => image_path = args.next().map(PathBuf::from),
            "--annotation" => annotation_path = args.next().map(PathBuf::from),
            "--output" => output_path = args.next().map(PathBuf::from),
            "--line-width-px" => {
                line_width_px = args
                    .next()
                    .ok_or(CliError::Usage)?
                    .parse()
                    .map_err(|_| CliError::Usage)?;
            }
            "--line-opacity" => {
                line_opacity = args
                    .next()
                    .ok_or(CliError::Usage)?
                    .parse()
                    .map_err(|_| CliError::Usage)?;
            }
            _ => return Err(CliError::Usage),
        }
    }

    Ok(RenderCommand {
        image_path: image_path.ok_or(CliError::Usage)?,
        annotation_path: annotation_path.ok_or(CliError::Usage)?,
        output_path: output_path.ok_or(CliError::Usage)?,
        line_width_px,
        line_opacity,
    })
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

        assert_eq!(command.image_path, PathBuf::from("input.jpg"));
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
}
