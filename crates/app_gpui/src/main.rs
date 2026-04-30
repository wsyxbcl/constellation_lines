use app_gpui::{
    export_outputs, match_summary, preview_path_for_annotation, render_preview_png,
    replace_project_image, save_annotation_atomic, toggle_match_used_for_fit, DiagnosticsSummary,
    LayerState, MatchSummary, ViewerArgs, ViewerError, ViewerProject, ViewerStyle,
};
use gpui::{
    div, img, prelude::*, px, rgb, size, App, Application, Bounds, Context, PathPromptOptions,
    SharedString, StatefulInteractiveElement, Window, WindowBounds, WindowOptions,
};
use std::env;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
struct StartupArgs {
    image_path: Option<PathBuf>,
    annotation_path: Option<PathBuf>,
    output_dir: Option<PathBuf>,
}

impl StartupArgs {
    fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, ViewerError> {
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
            annotation_path,
            output_dir,
        })
    }

    fn into_viewer_args(self) -> Option<ViewerArgs> {
        Some(ViewerArgs {
            image_path: self.image_path,
            annotation_path: self.annotation_path?,
            output_dir: self.output_dir,
        })
    }
}

struct ViewerApp {
    project: Option<ViewerProject>,
    pending_image_path: Option<PathBuf>,
    pending_annotation_path: Option<PathBuf>,
    output_dir: Option<PathBuf>,
    layers: LayerState,
    preview_path: Option<PathBuf>,
    preview_generation: u64,
    style: ViewerStyle,
    selected_match_index: usize,
    zoom: f32,
    pan_x: f32,
    pan_y: f32,
    status: String,
}

impl ViewerApp {
    fn new(project: ViewerProject) -> Result<Self, ViewerError> {
        let preview_generation = 0;
        let preview_path =
            preview_path_for_annotation(&project.annotation_path, preview_generation);
        let layers = LayerState::default();
        let style = ViewerStyle::default();
        render_preview_png(&project, &layers, style, &preview_path)?;
        Ok(Self {
            pending_image_path: Some(project.image_path.clone()),
            pending_annotation_path: Some(project.annotation_path.clone()),
            output_dir: Some(project.output_dir.clone()),
            project: Some(project),
            layers,
            preview_path: Some(preview_path),
            preview_generation,
            style,
            selected_match_index: 0,
            zoom: 0.12,
            pan_x: 0.0,
            pan_y: 0.0,
            status: "Ready".to_string(),
        })
    }

    fn empty(startup: StartupArgs) -> Self {
        Self {
            project: None,
            pending_image_path: startup.image_path,
            pending_annotation_path: startup.annotation_path,
            output_dir: startup.output_dir,
            layers: LayerState::default(),
            preview_path: None,
            preview_generation: 0,
            style: ViewerStyle::default(),
            selected_match_index: 0,
            zoom: 0.12,
            pan_x: 0.0,
            pan_y: 0.0,
            status: "Open an annotation to begin".to_string(),
        }
    }

    fn choose_annotation(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open annotation.json".into()),
        });
        self.status = "Opening annotation picker".to_string();
        cx.spawn(async move |this, cx| {
            let result = receiver.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.into_iter().next() {
                            this.pending_annotation_path = Some(path);
                            this.try_load_pending_project();
                        } else {
                            this.status = "No annotation selected".to_string();
                        }
                    }
                    Ok(Ok(None)) => this.status = "Annotation selection cancelled".to_string(),
                    Ok(Err(error)) => this.status = format!("Annotation picker failed: {error}"),
                    Err(error) => this.status = format!("Annotation picker failed: {error}"),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn choose_image(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open render image".into()),
        });
        self.status = "Opening image picker".to_string();
        cx.spawn(async move |this, cx| {
            let result = receiver.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.into_iter().next() {
                            this.open_or_replace_image(path);
                        } else {
                            this.status = "No image selected".to_string();
                        }
                    }
                    Ok(Ok(None)) => this.status = "Image selection cancelled".to_string(),
                    Ok(Err(error)) => this.status = format!("Image picker failed: {error}"),
                    Err(error) => this.status = format!("Image picker failed: {error}"),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn open_or_replace_image(&mut self, path: PathBuf) {
        if let Some(project) = self.project.as_mut() {
            match replace_project_image(project, path.clone()).and_then(|()| self.write_preview()) {
                Ok(()) => {
                    self.pending_image_path = Some(path.clone());
                    self.status = format!("Background image replaced: {}", path.display());
                }
                Err(error) => {
                    self.status = format!("Image replace failed: {error}");
                }
            }
        } else {
            self.pending_image_path = Some(path);
            self.try_load_pending_project();
        }
    }

    fn try_load_pending_project(&mut self) {
        let Some(annotation_path) = self.pending_annotation_path.clone() else {
            self.status = "Select annotation.json".to_string();
            return;
        };
        let args = ViewerArgs {
            image_path: self.pending_image_path.clone(),
            annotation_path,
            output_dir: self.output_dir.clone(),
        };
        match app_gpui::load_project(args).and_then(Self::new) {
            Ok(next) => {
                *self = next;
                self.status = "Project loaded".to_string();
            }
            Err(ViewerError::MissingImagePath) => {
                self.status =
                    "Annotation has no render_image_path; select a render image".to_string();
            }
            Err(error) => {
                self.status = format!("Project load failed: {error}");
            }
        }
    }

    fn toggle_lines(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.layers.lines = !self.layers.lines;
        self.refresh_preview(cx);
    }

    fn toggle_detected(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.layers.detected = !self.layers.detected;
        self.refresh_preview(cx);
    }

    fn toggle_catalog(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.layers.catalog = !self.layers.catalog;
        self.refresh_preview(cx);
    }

    fn toggle_matches(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.layers.matches = !self.layers.matches;
        self.refresh_preview(cx);
    }

    fn toggle_residuals(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.layers.residuals = !self.layers.residuals;
        self.refresh_preview(cx);
    }

    fn zoom_in(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.zoom = (self.zoom * 1.25).min(2.0);
        cx.notify();
    }

    fn zoom_out(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.zoom = (self.zoom / 1.25).max(0.03);
        cx.notify();
    }

    fn pan_left(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.pan_x -= 80.0;
        cx.notify();
    }

    fn pan_right(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.pan_x += 80.0;
        cx.notify();
    }

    fn pan_up(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.pan_y -= 80.0;
        cx.notify();
    }

    fn pan_down(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.pan_y += 80.0;
        cx.notify();
    }

    fn export(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.project.as_ref() else {
            self.status = "Open a project before exporting".to_string();
            cx.notify();
            return;
        };
        match export_outputs(project, self.style) {
            Ok(paths) => {
                self.status = format!(
                    "Exported {}, {}, and {}",
                    paths.composite.display(),
                    paths.overlay.display(),
                    paths.style.display()
                );
            }
            Err(error) => {
                self.status = format!("Export failed: {error}");
            }
        }
        cx.notify();
    }

    fn line_width_down(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.style = self.style.with_line_width_delta(-0.5);
        self.refresh_preview(cx);
    }

    fn line_width_up(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.style = self.style.with_line_width_delta(0.5);
        self.refresh_preview(cx);
    }

    fn opacity_down(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.style = self.style.with_line_opacity_delta(-0.05);
        self.refresh_preview(cx);
    }

    fn opacity_up(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.style = self.style.with_line_opacity_delta(0.05);
        self.refresh_preview(cx);
    }

    fn style_white(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.style = self.style.with_color([255, 255, 255]);
        self.refresh_preview(cx);
    }

    fn style_warm(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.style = self.style.with_color([255, 216, 160]);
        self.refresh_preview(cx);
    }

    fn style_cyan(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.style = self.style.with_color([92, 200, 255]);
        self.refresh_preview(cx);
    }

    fn previous_match(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.project.as_ref() else {
            self.status = "Open a project before inspecting matches".to_string();
            cx.notify();
            return;
        };
        let total = project.annotation.stars.matches.len();
        if total == 0 {
            self.status = "No matches".to_string();
        } else {
            self.selected_match_index = (self.selected_match_index + total - 1) % total;
            self.status = format!("Selected match {}", self.selected_match_index + 1);
        }
        cx.notify();
    }

    fn next_match(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.project.as_ref() else {
            self.status = "Open a project before inspecting matches".to_string();
            cx.notify();
            return;
        };
        let total = project.annotation.stars.matches.len();
        if total == 0 {
            self.status = "No matches".to_string();
        } else {
            self.selected_match_index = (self.selected_match_index + 1) % total;
            self.status = format!("Selected match {}", self.selected_match_index + 1);
        }
        cx.notify();
    }

    fn toggle_selected_match(
        &mut self,
        _: &gpui::ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(project) = self.project.as_mut() else {
            self.status = "Open a project before editing matches".to_string();
            cx.notify();
            return;
        };
        match toggle_match_used_for_fit(&mut project.annotation, self.selected_match_index) {
            Ok(summary) => {
                project.summary = DiagnosticsSummary::from_annotation(&project.annotation);
                match self.write_preview() {
                    Ok(()) => {
                        self.status = format!(
                            "Match usage updated: active {} / {}",
                            summary.active_matches, summary.total_matches
                        );
                    }
                    Err(error) => self.status = format!("Preview failed: {error}"),
                }
            }
            Err(error) => self.status = format!("Match update failed: {error}"),
        }
        cx.notify();
    }

    fn save_annotation(&mut self, _: &gpui::ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.project.as_ref() else {
            self.status = "Open a project before saving".to_string();
            cx.notify();
            return;
        };
        match save_annotation_atomic(project) {
            Ok(()) => {
                self.status = format!("Saved {}", project.annotation_path.display());
            }
            Err(error) => {
                self.status = format!("Save failed: {error}");
            }
        }
        cx.notify();
    }

    fn refresh_preview(&mut self, cx: &mut Context<Self>) {
        match self.write_preview() {
            Ok(()) => self.status = "Preview updated".to_string(),
            Err(error) => self.status = format!("Preview failed: {error}"),
        }
        cx.notify();
    }

    fn write_preview(&mut self) -> Result<(), ViewerError> {
        let Some(project) = self.project.as_ref() else {
            return Err(ViewerError::Usage);
        };
        self.preview_generation += 1;
        let preview_path =
            preview_path_for_annotation(&project.annotation_path, self.preview_generation);
        render_preview_png(project, &self.layers, self.style, &preview_path)?;
        self.preview_path = Some(preview_path);
        Ok(())
    }
}

impl Render for ViewerApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(project) = self.project.as_ref() else {
            return div()
                .size_full()
                .flex()
                .flex_col()
                .bg(rgb(0x171717))
                .text_color(rgb(0xe5e5e5))
                .child(
                    div()
                        .h(px(44.0))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .px_3()
                        .border_b_1()
                        .border_color(rgb(0x333333))
                        .child(toolbar_button(
                            "Open Annotation",
                            cx.listener(Self::choose_annotation),
                        ))
                        .child(toolbar_button("Open Image", cx.listener(Self::choose_image))),
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .w(px(520.0))
                                .flex()
                                .flex_col()
                                .gap_3()
                                .p_4()
                                .border_1()
                                .border_color(rgb(0x333333))
                                .bg(rgb(0x202020))
                                .child(
                                    div()
                                        .text_lg()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .child("Open Project"),
                                )
                                .child(label("Select annotation.json first. If it records image.render_image_path, the image opens automatically.".to_string()))
                                .child(label(format!(
                                    "annotation: {}",
                                    format_path(self.pending_annotation_path.as_ref())
                                )))
                                .child(label(format!(
                                    "image: {}",
                                    format_path(self.pending_image_path.as_ref())
                                )))
                                .child(label(format!(
                                    "output dir: {}",
                                    format_path(self.output_dir.as_ref())
                                )))
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(rgb(0xd6b26d))
                                        .child(self.status.clone()),
                                ),
                        ),
                );
        };
        let Some(preview_path) = self.preview_path.as_ref() else {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgb(0x171717))
                .text_color(rgb(0xe5e5e5))
                .child("Preview is not ready");
        };
        let summary = &project.summary;
        let selected_match = match_summary(&project.annotation, self.selected_match_index);
        let image_width = project.annotation.image.width_px as f32 * self.zoom;
        let image_height = project.annotation.image.height_px as f32 * self.zoom;
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x171717))
            .text_color(rgb(0xe5e5e5))
            .child(
                div()
                    .h(px(44.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .border_b_1()
                    .border_color(rgb(0x333333))
                    .child(toolbar_button("Zoom +", cx.listener(Self::zoom_in)))
                    .child(toolbar_button("Zoom -", cx.listener(Self::zoom_out)))
                    .child(toolbar_button("Left", cx.listener(Self::pan_left)))
                    .child(toolbar_button("Right", cx.listener(Self::pan_right)))
                    .child(toolbar_button("Up", cx.listener(Self::pan_up)))
                    .child(toolbar_button("Down", cx.listener(Self::pan_down)))
                    .child(toolbar_button("Export", cx.listener(Self::export)))
                    .child(toolbar_button(
                        "Replace Image",
                        cx.listener(Self::choose_image),
                    ))
                    .child(
                        div()
                            .text_sm()
                            .child(format!("Zoom {:.0}%", self.zoom * 100.0)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .size_full()
                    .child(
                        div()
                            .id("viewport")
                            .flex_1()
                            .overflow_hidden()
                            .bg(rgb(0x0a0a0a))
                            .child(
                                div()
                                    .absolute()
                                    .left(px(self.pan_x))
                                    .top(px(self.pan_y))
                                    .child(
                                        img(preview_path.clone())
                                            .w(px(image_width))
                                            .h(px(image_height)),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .w(px(300.0))
                            .h_full()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .p_3()
                            .border_l_1()
                            .border_color(rgb(0x333333))
                            .bg(rgb(0x202020))
                            .child(
                                div()
                                    .text_lg()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .child("Layers"),
                            )
                            .child(layer_button(
                                "Lines",
                                self.layers.lines,
                                cx.listener(Self::toggle_lines),
                            ))
                            .child(layer_button(
                                "Detected",
                                self.layers.detected,
                                cx.listener(Self::toggle_detected),
                            ))
                            .child(layer_button(
                                "Catalog",
                                self.layers.catalog,
                                cx.listener(Self::toggle_catalog),
                            ))
                            .child(layer_button(
                                "Matches",
                                self.layers.matches,
                                cx.listener(Self::toggle_matches),
                            ))
                            .child(layer_button(
                                "Residuals",
                                self.layers.residuals,
                                cx.listener(Self::toggle_residuals),
                            ))
                            .child(
                                div()
                                    .mt_4()
                                    .text_lg()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .child("Style"),
                            )
                            .child(label(format!("width: {:.1}px", self.style.line_width_px)))
                            .child(toolbar_button(
                                "Width -",
                                cx.listener(Self::line_width_down),
                            ))
                            .child(toolbar_button("Width +", cx.listener(Self::line_width_up)))
                            .child(label(format!(
                                "opacity: {:.0}%",
                                self.style.line_opacity * 100.0
                            )))
                            .child(toolbar_button("Opacity -", cx.listener(Self::opacity_down)))
                            .child(toolbar_button("Opacity +", cx.listener(Self::opacity_up)))
                            .child(label(format!(
                                "color: #{:02x}{:02x}{:02x}",
                                self.style.line_rgb[0],
                                self.style.line_rgb[1],
                                self.style.line_rgb[2]
                            )))
                            .child(toolbar_button("White", cx.listener(Self::style_white)))
                            .child(toolbar_button("Warm", cx.listener(Self::style_warm)))
                            .child(toolbar_button("Cyan", cx.listener(Self::style_cyan)))
                            .child(
                                div()
                                    .mt_4()
                                    .text_lg()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .child("Diagnostics"),
                            )
                            .child(label(format!(
                                "image: {} x {}",
                                summary.image_size.0, summary.image_size.1
                            )))
                            .child(label(format!("matched stars: {}", summary.matched_stars)))
                            .child(label(format!(
                                "residual vectors: {}",
                                summary.residual_vectors
                            )))
                            .child(label(format!(
                                "rms before TPS: {}",
                                format_optional(summary.rms_before_tps_px)
                            )))
                            .child(label(format!(
                                "rms after TPS: {}",
                                format_optional(summary.rms_after_tps_px)
                            )))
                            .child(label(format!(
                                "max residual: {}",
                                format_optional(summary.max_residual_px)
                            )))
                            .child(label(format!("TPS: {}", summary.tps_status)))
                            .child(label(format!("centroid order: {}", summary.centroid_order)))
                            .child(label(format!(
                                "export dir: {}",
                                project.output_dir.display()
                            )))
                            .child(label(format!("image: {}", project.image_path.display())))
                            .child(
                                div()
                                    .mt_4()
                                    .text_lg()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .child("Advanced Match Inspector"),
                            )
                            .child(
                                div().text_xs().text_color(rgb(0xd6b26d)).child(
                                    "Toggle Use does not refit TPS; saving disables stale TPS.",
                                ),
                            )
                            .child(toolbar_button(
                                "Prev Match",
                                cx.listener(Self::previous_match),
                            ))
                            .child(toolbar_button("Next Match", cx.listener(Self::next_match)))
                            .child(toolbar_button(
                                "Toggle Use",
                                cx.listener(Self::toggle_selected_match),
                            ))
                            .child(toolbar_button(
                                "Save Annotation",
                                cx.listener(Self::save_annotation),
                            ))
                            .child(match_detail(selected_match))
                            .child(
                                div()
                                    .mt_4()
                                    .text_xs()
                                    .text_color(rgb(0xb0b0b0))
                                    .child(self.status.clone()),
                            ),
                    ),
            )
    }
}

fn main() {
    let startup = match StartupArgs::parse(env::args().skip(1)) {
        Ok(args) => args,
        Err(error) => {
            eprintln!("app_gpui: {error}");
            std::process::exit(2);
        }
    };
    let app = if let Some(args) = startup.clone().into_viewer_args() {
        match app_gpui::load_project(args.clone()) {
            Ok(project) => match ViewerApp::new(project) {
                Ok(app) => app,
                Err(error) => {
                    eprintln!("app_gpui: {error}");
                    std::process::exit(1);
                }
            },
            Err(error @ ViewerError::MissingImagePath)
            | Err(error @ ViewerError::ImageDoesNotExist(_)) => {
                let mut app = ViewerApp::empty(StartupArgs {
                    image_path: args.image_path,
                    annotation_path: Some(args.annotation_path),
                    output_dir: args.output_dir,
                });
                app.status = format!("{error}; select a render image");
                app
            }
            Err(error) => {
                eprintln!("app_gpui: {error}");
                std::process::exit(1);
            }
        }
    } else {
        ViewerApp::empty(startup)
    };

    Application::new().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1400.0), px(900.0)), cx);
        let mut app = Some(app);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |_, cx| cx.new(|_| app.take().expect("viewer app already opened")),
        )
        .unwrap();
        cx.activate(true);
    });
}

fn toolbar_button(
    label: &'static str,
    listener: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(SharedString::from(format!("toolbar-{label}")))
        .px_2()
        .py_1()
        .rounded_sm()
        .bg(rgb(0x303030))
        .hover(|style| style.bg(rgb(0x404040)))
        .text_sm()
        .child(label)
        .on_click(listener)
}

fn layer_button(
    label: &'static str,
    enabled: bool,
    listener: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let marker = if enabled { "[x]" } else { "[ ]" };
    div()
        .id(SharedString::from(format!("layer-{label}")))
        .px_2()
        .py_1()
        .rounded_sm()
        .bg(if enabled {
            rgb(0x2f3b32)
        } else {
            rgb(0x303030)
        })
        .hover(|style| style.bg(rgb(0x404040)))
        .text_sm()
        .child(format!("{marker} {label}"))
        .on_click(listener)
}

fn label(text: String) -> impl IntoElement {
    div().text_sm().child(text)
}

fn match_detail(summary: Option<MatchSummary>) -> impl IntoElement {
    let Some(summary) = summary else {
        return div().text_sm().child("No match selected");
    };
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(label(format!(
            "match: {} / {}",
            summary.index + 1,
            summary.total
        )))
        .child(label(format!("detected: {}", summary.detected_id)))
        .child(label(format!("catalog: {}", summary.catalog_id)))
        .child(label(format!(
            "used for fit: {}",
            if summary.used_for_fit { "yes" } else { "no" }
        )))
        .child(label(format!(
            "residual: {} px",
            format_optional(summary.residual_length_px)
        )))
}

fn format_optional(value: Option<f64>) -> String {
    value
        .map(|value| format!("{value:.3}"))
        .unwrap_or_else(|| "none".to_string())
}

fn format_path(path: Option<&PathBuf>) -> String {
    path.map(|path| path.display().to_string())
        .unwrap_or_else(|| "not selected".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_args_allow_empty_gui_launch() {
        let args = StartupArgs::parse(Vec::<String>::new()).unwrap();
        assert_eq!(
            args,
            StartupArgs {
                image_path: None,
                annotation_path: None,
                output_dir: None,
            }
        );
        assert!(args.into_viewer_args().is_none());
    }

    #[test]
    fn startup_args_accept_scripted_launch() {
        let args = StartupArgs::parse([
            "--image".to_string(),
            "render.jpg".to_string(),
            "--annotation".to_string(),
            "annotation.json".to_string(),
            "--output-dir".to_string(),
            "out".to_string(),
        ])
        .unwrap();
        let viewer_args = args.into_viewer_args().unwrap();
        assert_eq!(viewer_args.image_path, Some(PathBuf::from("render.jpg")));
        assert_eq!(
            viewer_args.annotation_path,
            PathBuf::from("annotation.json")
        );
        assert_eq!(viewer_args.output_dir, Some(PathBuf::from("out")));
    }
}
