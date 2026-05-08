# Roadmap: Single-Image Constellation Annotation Tool

This file is the operational task tracker for this project.

## Goal

Build a maintainable single-image constellation annotation workflow for wide-angle astrophotography.

The v1 product should let a photographer:

1. solve an uncorrected RAW/JPEG pair with shared geometry;
2. generate a stable `annotation.json` file;
3. preview constellation lines, stars, labels, and diagnostics;
4. mask the foreground so annotations only appear in the sky;
5. tune overlay style interactively;
6. export a finished composite image and optional transparent overlay.

## Hard Constraints

- The solver and renderer must be decoupled by `annotation.json`.
- The Python solver should not render the final image in v1.
- The Rust renderer must work without the GPUI app.
- RAW and JPEG geometry may be assumed identical only when the user avoids crop, resize, rotation, lens correction, and perspective correction.
- TPS should be a residual correction layer after a global projection model, not a replacement for the global model.
- PyO3/Rust solver acceleration is optional and must be justified by profiling.
- Source images must remain unmodified.

## Target Architecture

```text
Python solver pipeline
  RAW/JPEG geometry assumptions
  star detection
  plate solving
  catalog matching
  global projection fitting
  optional TPS residual correction
  annotation.json

Rust headless renderer
  edited JPEG/PNG
  annotation.json
  optional sky_mask.png
  optional style.json
  composite output
  optional transparent overlay

GPUI app
  preview
  layer toggles
  mask editing
  style controls
  match diagnostics
  export workflow
```

## Product Decisions Already Made

- The primary use case is single-image finishing, not batch automation.
- The initial lens scope is ordinary wide-angle astrophotography, not full-sky/fisheye-first solving.
- The edited JPEG and RAW may be assumed to share geometry if the user follows strict no-correction rules.
- Composite export is the primary output; overlay export is optional but should remain supported.
- Rust is most useful first for schema, rendering, mask composition, and GPUI interaction.
- Python remains the preferred v1 backend for astronomy libraries and calibration experiments.

---

## Agent Work

### M0: Repository and Workspace Bootstrap

- [x] Create the initial repository layout.
- [x] Add `AGENTS.md` and `ROADMAP.md` to the repository root.
- [x] Decide whether the initial repository is a Rust workspace with a `python/` subdirectory or a Python project with embedded Rust crates.
- [x] Add minimal README describing the v1 architecture.
- [x] Add `.gitignore` entries for Python caches, Rust build outputs, generated images, local RAW/JPEG fixtures, and virtual environments.
- [x] Add a small `examples/` or `fixtures/` layout for reproducible sample inputs and outputs.

Verification:

- [x] Repository opens cleanly.
- [x] `cargo metadata` works once Rust workspace files exist.
- [x] Python package imports work once Python scaffolding exists.

Verification notes:

- `cargo metadata --format-version 1` passes and lists `annotation_schema`, `geometry_core`, and `render_core`.
- `cargo fmt --all -- --check` passes.
- `cargo test --workspace` passes with one bootstrap unit test per Rust crate.
- `PYTHONPATH=python python -c "import solver_pipeline; print(solver_pipeline.__version__)"` prints `0.0.0-bootstrap`.

### M1: Annotation Schema

- [x] Define `annotation.json` v0.1 schema.
- [x] Include schema version, image coordinate space, source geometry assumptions, plate solution, projection parameters, quality metrics, stars, constellation polylines, and debug residual data.
- [x] Define mask metadata separately from the source image.
- [x] Define optional style metadata without making style required for solving.
- [x] Add example `annotation.json` fixture.
- [x] Add schema roundtrip tests in Rust using `serde`.
- [x] Add Python-side schema generation tests or validation helpers.

Verification:

- [x] Rust can parse and write the example `annotation.json` without losing required fields.
- [x] Python can emit JSON accepted by the Rust schema crate.
- [x] Coordinates and units are explicit in the fixture.

Verification notes:

- `cargo fmt --all -- --check` passes.
- `cargo test --workspace` passes, including Rust fixture parse/roundtrip, optional mask/style, enum failure, extra-field tolerance, and `validate_basic()` tests.
- `PYTHONPATH=python python -m pytest python` passes for the Python annotation helper.

### M2: Python Solver Decoupling

- [x] Identify all current Python drawing code and isolate it from the solving pipeline.
- [x] Preserve existing solving behavior while replacing final drawing with `annotation.json` output.
- [x] Keep RAW loading, star detection, catalog matching, projection fitting, and diagnostics in Python.
- [x] Add a CLI entry point such as `python -m solver_pipeline solve ...`.
- [x] Make the solver accept a RAW path and a render-image path.
- [x] Record geometry assumptions and image dimensions in output JSON.
- [x] Emit debug residual data for matched stars.

Verification:

- [x] Running the solver on a fixture produces `annotation.json`.
- [ ] Existing solved star coordinates are comparable to the previous Python output.
- [x] No final composite image is drawn by the Python solver.

Verification notes:

- `PYTHONPATH=python python -m pytest python` passes with default tests that do not require RAW files, `rawpy`, or `tetra3`.
- `cargo test --workspace` passes.
- `cargo fmt --all -- --check` passes.
- `cargo clippy --workspace --all-targets -- -D warnings` passes.
- The M2 solve path is JSON-only and uses atomic output replacement.
- Manual RAW smoke command with `py312` and explicit `--focal-length-mm` writes `/tmp/constellation-lines-annotation.json`.
- Smoke output loads as JSON with schema `0.1.0`, image size `6000 x 4000`, and 281 sampled constellation lines.
- Installed `tetra3` warns that tuple distortion `[-0.5, 0]` is ignored; M3/M2 follow-up should review solver distortion handling.

### M3: Global Projection and Line Sampling Cleanup

- [x] Normalize internal angle units and document them.
- [x] Make global projection parameters explicit in the schema.
- [x] Sample constellation lines with deterministic render-pixel vector shortening.
- [x] Avoid slope-based line splitting that fails for vertical segments.
- [x] Store final constellation polylines as render-image pixel coordinates.
- [x] Keep enough metadata to regenerate or debug the polylines later.

Verification:

- [x] Vertical and near-vertical constellation segments render without division-by-zero issues.
- [x] Polyline points stay within expected image bounds or are clipped by the renderer.
- [x] The same input solution generates deterministic line samples.

Verification notes:

- `PYTHONPATH=python python -m pytest python` passes.
- `cargo fmt --all -- --check` passes.
- `cargo clippy --workspace --all-targets -- -D warnings` passes.
- `cargo test --workspace` passes.
- M3 keeps annotation schema v0.1 unchanged and records sampling metadata in `diagnostics.solver_messages`.
- `shorten_line_segment_px()` is a pure render-pixel geometry helper with tests for vertical, near-vertical, non-finite, coincident, too-short boundary, and deterministic output.
- Manual RAW smoke command with `py312` and explicit `--focal-length-mm` writes `/tmp/constellation-lines-annotation-m3.json`.
- Smoke output loads as JSON with schema `0.1.0`, image size `6000 x 4000`, and 281 sampled constellation lines.
- Smoke skipped reason stats: `outside_visibility_threshold=395`.

### M4: TPS Residual Correction

- [x] Keep the global projection model as the base transform.
- [x] Fit TPS over synthetic render-coordinate residual control stars.
- [x] Add deterministic outlier rejection before TPS fitting.
- [x] Add smoothing and minimum-control options.
- [x] Store residual metrics before and after TPS when TPS is fitted.
- [x] Store control-point inclusion/exclusion status in debug data.
- [x] Apply TPS to global-projected endpoints before M3 vector shortening.

Verification:

- [x] `rms_after_tps_px` is reportable when TPS is fitted.
- [x] Rejecting an outlier changes the usable control set predictably.
- [x] TPS can be disabled and the renderer still works with the global projection output.
- [ ] Real sample TPS correction is fitted from render-coordinate control points.

Verification notes:

- M4 completion level: TPS path and diagnostics complete. Real sample TPS correction is not complete because current matched-star coordinates are solve-crop coordinates, not render-image control points.
- `PYTHONPATH=python python -m pytest python` passes.
- `cargo fmt --all -- --check` passes.
- `cargo clippy --workspace --all-targets -- -D warnings` passes.
- `cargo test --workspace` passes.
- TPS helper tests cover non-finite filtering, residual outlier rejection, insufficient controls, SciPy-unavailable skip diagnostics, and synthetic RMS reduction.
- Projection tests cover optional endpoint warp before M3 vector shortening and `tps: skipped_line ... reason=non_finite_corrected_point`.
- CLI defaults keep TPS disabled. `--enable-tps`, `--tps-min-control-points`, and `--tps-max-control-residual-px` are accepted without importing SciPy at CLI import time.
- Manual RAW smoke command with `py312`, explicit `--focal-length-mm`, and `--enable-tps` writes `/tmp/constellation-lines-annotation-m4-tps.json`.
- Smoke output loads as JSON with schema `0.1.0`, image size `6000 x 4000`, 281 sampled constellation lines, `projection.residual_correction.enabled=false`, and `tps: skipped reason=no_render_coordinate_control_points`.

### M5: Rust Headless Renderer

- [x] Reuse the Rust annotation schema crate.
- [x] Implement the headless rendering crate.
- [x] Load edited JPEG/PNG images through `render_cli`.
- [x] Load `annotation.json`.
- [x] Render constellation polylines with anti-aliasing through `tiny-skia`.
- [ ] Render star dots and optional labels.
- [x] Support minimal runtime style configuration: line width and opacity.
- [x] Export a composite image.
- [ ] Export an optional transparent overlay file from the CLI.
- [x] Document current color-profile and metadata behavior as not preserved in M5.

Verification:

- [x] `cargo test --workspace` passes.
- [x] A CLI command can render a fixture annotation onto a fixture image.
- [x] Composite and overlay outputs are generated deterministically enough for smoke tests.

Verification notes:

- M5 completion level: constellation-line overlay and composite rendering complete. Stars, labels, mask-aware composition, transparent overlay file export, glow, and style polish remain later milestones.
- `render_core` exposes `render_overlay()` and `render_composite()`.
- `render_core` uses `tiny-skia` for stroked anti-aliased line rendering and returns `image::RgbaImage`.
- `render_cli` supports `render --image --annotation --output --line-width-px --line-opacity`.
- M5 does not preserve ICC/color-profile or source image metadata when writing PNG output.
- `cargo fmt --all -- --check` passes.
- `cargo clippy --workspace --all-targets -- -D warnings` passes.
- `cargo test --workspace` passes.
- `PYTHONPATH=python python -m pytest python` passes.
- Manual RAW/JPEG smoke writes `/tmp/constellation-lines-annotation-m5.json` and `/tmp/constellation-lines-composite-m5.png`.
- Smoke composite opens as RGBA PNG with dimensions `6000 x 4000`; line segments were visually confirmed in the output image.

### M6: Usable CLI Workflow And Overlay Export

- [x] Document the end-to-end README workflow: solve -> render composite -> render overlay.
- [x] Allow `render_cli` to infer `--image` from `annotation.image.render_image_path`.
- [x] Add `--overlay-output` for transparent overlay export.
- [x] Validate `--line-opacity` and `--line-width-px`.
- [x] Add `scripts/smoke_real_sample.sh`.
- [x] Document geometry constraints and common failures.
- [x] Record recommended style parameters for real samples.

Verification:

- [x] Real sample can be solved and rendered by following README only.
- [x] Smoke script writes `annotation.json`, `composite.png`, and `overlay.png`.
- [x] `render_cli` works with `--annotation` + `--output` when `render_image_path` exists.
- [x] Overlay PNG can be opened in external editors.
- [x] Failure messages are clear for missing image, dimension mismatch, and invalid style args.

Verification notes:

- `bash -n scripts/smoke_real_sample.sh` passes.
- `cargo fmt --all -- --check` passes.
- `cargo clippy --workspace --all-targets -- -D warnings` passes.
- `cargo test --workspace` passes.
- `PYTHONPATH=python python -m pytest python` passes.
- `PYTHON_BIN=py312/bin/python OUTPUT_DIR=/tmp/constellation-lines-smoke-m6 scripts/smoke_real_sample.sh` writes `annotation.json`, `composite.png`, and `overlay.png`.
- M6 smoke render uses inferred `annotation.image.render_image_path`; no explicit `--image` is passed to `render_cli`.
- Smoke output images open at `6000 x 4000`; overlay opens as `RGBA` PNG with non-transparent pixels.
- Invalid style smoke command reports `render_cli: invalid --line-opacity: expected finite value in 0.0..=1.0, got 1.5`.
- Unit tests cover missing image and dimension-mismatch error messages.

### M7: Render-Coordinate Star Matching And Calibration Debug

- [x] Map detected/matched stars into render-image pixel coordinates when the RAW/JPEG geometry assumption allows it.
- [x] Populate `stars.detected`, `stars.catalog`, `stars.matches`, and `diagnostics.residual_vectors` with render-image coordinates.
- [x] Compute global-projection residual metrics from real matched stars.
- [ ] Fit TPS from real render-coordinate control points when enough valid controls exist.
- [ ] Apply real TPS correction to constellation endpoints before final line shortening.
- [x] Add diagnostics that distinguish solver crop coordinates, RAW coordinates, and render-image coordinates.
- [x] Add debug output or CLI inspection for matched-star residuals.

Verification:

- [x] Real sample annotation contains matched stars in render-image pixel coordinates.
- [x] Residual vectors are visible and inspectable in `annotation.json`.
- [x] `rms_before_tps_px` and `max_residual_px` are reported from real matched-star residuals.
- [ ] Real sample TPS correction is fitted from render-coordinate control points.

Verification notes:

- M7 completion level: real matched-star residual data path complete. Real TPS application remains a follow-up because M7 does not require TPS to be enabled or fitted.
- `PYTHONPATH=python python -m pytest python` passes.
- `cargo fmt --all -- --check` passes.
- `cargo clippy --workspace --all-targets -- -D warnings` passes.
- `cargo test --workspace` passes.
- Real smoke command `PYTHON_BIN=py312/bin/python OUTPUT_DIR=/tmp/constellation-lines-smoke-m7 scripts/smoke_real_sample.sh` writes `annotation.json`, `composite.png`, and `overlay.png`.
- Real smoke annotation contains 147 detected stars, 147 catalog stars, 147 matches, and 147 residual vectors.
- Real smoke quality reports `rms_before_tps_px=2.7980878951052635` and `max_residual_px=5.554308331968826`.
- Real smoke diagnostics record `centroid_order=yx`, solve crop origin `x=2516 y=1516`, raw image size `6032 x 4032`, render image size `6000 x 4000`, render scale `x=0.9946949602122016 y=0.9920634920634921`, and `tps: disabled`.
- M7.1 fixes TPS quality wiring so fitted TPS writes `quality.rms_after_tps_px`.
- Additional ARW smoke findings:
  - `DSC03748.ARW` with 21.0 mm focal length has 105 matched stars, no-TPS `rms_before_tps_px=26.351420524760023`, TPS uses all 105 controls, and center/overall alignment is usable.
  - `DSC06377.ARW` with 21.0 mm focal length has 118 matched stars, no-TPS `rms_before_tps_px=199.07287195259372`, TPS uses 33 of 118 controls after outlier rejection, and edge residuals remain visible.

### M8: Minimal GPUI Viewer And Debug Shell

- [x] Create a minimal GPUI app.
- [x] Open a render image.
- [x] Open `annotation.json`.
- [x] Display the image with overlay preview.
- [x] Add layer toggles for constellation lines, detected stars, catalog stars, matches, and residual vectors.
- [x] Add basic pan and zoom.
- [x] Add export actions for composite and overlay.
- [x] Keep the renderer reusable outside GPUI.
- [x] Surface solver/render diagnostics in a compact panel.

Verification:

- [x] The app opens a real sample image and annotation.
- [x] Layer toggles update the preview.
- [x] Exported files match the headless renderer's expected behavior.

Verification notes:

- `cargo build -p app_gpui` passes.
- `cargo fmt --all -- --check` passes.
- `cargo clippy --workspace --all-targets -- -D warnings` passes.
- `cargo test -p app_gpui` passes with 6 unit tests covering argument parsing, image inference, diagnostics summary, export paths, preview/export rendering, and match-only debug rendering.
- `cargo test --workspace` passes.
- `PYTHONPATH=python python -m pytest python` passes.
- `timeout 30s cargo run -p app_gpui -- --image /tmp/constellation-lines-dsc03748/render.jpg --annotation /tmp/constellation-lines-dsc03748/tps-after-quality/annotation.json` enters the GPUI event loop and is terminated by `timeout`.
- The real-sample launch writes `/tmp/constellation-lines-dsc03748/tps-after-quality/gpui-preview.png`, an `RGBA` PNG at `7968 x 5320`.
- M8 keeps editing, mask support, style controls, solver launch, and match disabling for later milestones.

### M9: Advanced Match Inspector

- [x] Display detected stars and catalog stars as separate layers.
- [x] Display matched star pairs.
- [x] Display residual vectors.
- [x] Provide an advanced control for disabling a matched control point.
- [x] Recompute residual metrics after match usage changes and mark stale TPS output invalid.
- [x] Persist match usage state in `annotation.json`.
- [x] Warn that the GUI does not refit TPS and saving disables stale TPS output.

Verification:

- [x] Disabling a control point updates diagnostics.
- [x] Re-export uses the updated control-point set for residual diagnostics.
- [x] Debug data remains inspectable after edits.

Verification notes:

- `cargo fmt --all -- --check` passes.
- `cargo clippy --workspace --all-targets -- -D warnings` passes.
- `cargo test --workspace` passes.
- `PYTHONPATH=python python -m pytest python` passes.
- `cargo test -p app_gpui` passes with 12 unit tests, including match summary extraction, `used_for_fit` toggling, residual vector sync, stale TPS invalidation, invalid index errors, and atomic annotation save.
- `timeout 30s cargo run -p app_gpui -- --image /tmp/constellation-lines-dsc03748/render.jpg --annotation /tmp/constellation-lines-dsc03748/tps-after-quality/annotation.json` reaches the GPUI event loop and is terminated by `timeout`.
- M9 is positioned as `Advanced Match Inspector`, not the primary workflow. It does not refit TPS in Rust. Match edits set `quality.rms_after_tps_px=null`, disable the existing residual correction, and record `match_editor: updated used_for_fit ... tps_stale=true`.
- Wiring GPUI to Python TPS recompute remains future work.

### M10: Usable GPUI App Workflow And Export Polish

- [x] Keep the first screen focused on the image workspace.
- [x] Improve app launch and usage documentation.
- [x] Add UI controls for line width, opacity, and color presets.
- [x] Add style presets for white, warm, and cyan.
- [x] Save style settings separately from solving data.
- [x] Add export directory selection through `--output-dir`.
- [x] Add clear success/failure messages.
- [x] Keep Advanced Match Inspector secondary and avoid expanding manual match editing.

Verification:

- [x] Style changes update preview without re-running the solver.
- [x] Composite export reflects the active style.
- [x] Overlay export remains available.
- [x] App usage is clear without reading implementation notes.

Verification notes:

- `cargo build -p app_gpui` passes.
- `cargo test -p app_gpui` passes with 14 unit tests, including `--output-dir`, style clamping, active style export, and separate style JSON.
- `cargo fmt --all -- --check` passes.
- `cargo clippy --workspace --all-targets -- -D warnings` passes.
- `cargo test --workspace` passes.
- `PYTHONPATH=python python -m pytest python` passes.
- `timeout 30s cargo run -p app_gpui -- --image /tmp/constellation-lines-dsc03748/render.jpg --annotation /tmp/constellation-lines-dsc03748/tps-after-quality/annotation.json --output-dir /tmp/constellation-lines-gpui-m10` reaches the GPUI event loop and is terminated by `timeout`.
- Export output directory is created on Export, not at app launch.

### R0: `constellation-gpui` Preview Release Candidate

- [x] Cut the `constellation-gpui` branch from the current GPUI preview work.
- [x] Define preview release scope and limitations.
- [x] Add one user-facing workflow script for solve -> render -> GPUI.
- [x] Rewrite README around the user workflow first.
- [x] Verify script syntax and help output.
- [x] Verify existing Rust and Python tests.
- [x] Verify integrated render path without launching GUI.
- [x] Commit release-candidate integration.

Verification:

- [x] `bash -n scripts/constellation_gpui.sh scripts/smoke_real_sample.sh` passes.
- [x] `scripts/constellation_gpui.sh --help` prints usage.
- [x] `scripts/constellation_gpui.sh --raw /home/wsyxbcl/Downloads/Telegram\ Desktop/DSC03748.ARW --image /tmp/constellation-lines-dsc03748/render.jpg --output-dir /tmp/constellation-lines-dsc03748/tps-after-quality --skip-solve --no-gui` renders `composite.png` and `overlay.png` from an existing annotation.
- [x] `cargo fmt --all -- --check` passes.
- [x] `cargo clippy --workspace --all-targets -- -D warnings` passes.
- [x] `cargo test --workspace` passes.
- [x] `PYTHONPATH=python python -m pytest python` passes.

### R1: App-First Preview Workflow

- [x] Keep Python solving environment user-managed for the preview release.
- [x] Keep the Rust app limited to opening an edited JPEG/PNG plus `annotation.json`.
- [x] Allow the GPUI app to start without CLI file arguments.
- [x] Add native file selection for `annotation.json`.
- [x] Add native file selection for render images when the annotation cannot infer one.
- [x] Allow replacing the background JPEG/PNG while a project is already open.
- [x] Adapt small centered RAW-to-JPEG dimension crops during background replacement.
- [x] Keep CLI argument launch working for scripted workflows.

Verification:

- [x] `cargo build -p app_gpui` passes.
- [x] `cargo test -p app_gpui` passes.
- [x] Existing workspace Rust and Python checks still pass.

Verification notes:

- `cargo test -p app_gpui` passes.
- `cargo fmt --all -- --check` passes.
- `cargo clippy --workspace --all-targets -- -D warnings` passes.
- `cargo test --workspace` passes.
- `PYTHONPATH=python python -m pytest python` passes.
- `app_gpui` now accepts no CLI arguments and shows an app-first open screen.
- Native file selection can choose `annotation.json` first and then a render image when the annotation cannot infer one.
- `Replace Image` swaps the current background image without reloading or mutating the annotation, while enforcing the annotation dimensions.
- Small centered crops, for example `7968 x 5320` annotation coordinates replaced by a `7960 x 5312` JPEG, shift render-space coordinates in memory and record a `gpui: centered_crop_adapted ...` diagnostic.
- Existing `--image`, `--annotation`, and `--output-dir` launch arguments still work for scripts.

### R2: Linear TIFF Solver Input

- [x] Allow the Python solver input path to be a linear `.tif` or `.tiff`.
- [x] Keep camera RAW inputs on the existing rawpy path.
- [x] Use TIFF pixels directly without applying display gamma.
- [x] Use the green channel for RGB TIFF and the single plane for grayscale TIFF.
- [x] Keep default Python tests free of rawpy/tetra3 runtime dependencies.
- [x] Document RAW-or-TIFF solver input in README and workflow script help.

Verification:

- [x] `PYTHONPATH=python python -m pytest python` passes.
- [x] Existing Rust checks still pass.

Verification notes:

- `PYTHONPATH=python python -m pytest python` passes with TIFF solver input helper tests.
- `cargo fmt --all -- --check` passes.
- `cargo clippy --workspace --all-targets -- -D warnings` passes.
- `cargo test --workspace` passes.
- `.tif` and `.tiff` solver inputs load through Pillow/NumPy and do not import rawpy.
- Camera RAW solver inputs continue to load through rawpy postprocess.

### M11: Profiling and Optional Rust Solver Kernels

- [ ] Profile the Python solver on representative images.
- [ ] Record timings for RAW loading, star detection, plate solving, optimization, TPS fitting, and JSON export.
- [ ] Identify whether projection math or residual calculation is a real bottleneck.
- [ ] If justified, move pure math kernels into `geometry_core` first.
- [ ] Add golden tests comparing Rust geometry results against Python/Astropy fixtures.
- [ ] Add PyO3 wrappers only after pure Rust kernels are stable.

Verification:

- [ ] Profiling notes identify measured bottlenecks.
- [ ] Rust acceleration is not added without a measurable target.
- [ ] Golden tests protect solver behavior before replacing Python internals.

### M12: Packaging and Documentation

- [ ] Document the required RAW/JPEG geometry rules.
- [ ] Document the v1 workflow.
- [ ] Document CLI usage for the solver and renderer.
- [ ] Document GPUI usage for preview, masks, style, and export.
- [ ] Add platform notes for Linux/Wayland first.
- [ ] Add packaging notes for Windows and macOS later.
- [ ] Document known limitations.

Verification:

- [ ] A new user can follow the README to generate a composite output from a sample image.
- [ ] Limitations are explicit and not hidden in implementation details.

---

## User Work

- [x] Choose the repository/project name: `constellation-lines`.
- [ ] Choose the license and verify licenses for bundled star catalogs and constellation-line data.
- [x] Provide at least one representative RAW/JPEG pair with identical geometry for fixtures or private testing.
- [x] Decide whether sample images can be committed, stored externally, or kept private: existing samples can remain in the repository.
- [ ] Decide default visual style: line color, opacity, label language, label density, and glow.
- [ ] Decide whether the first GPUI version should invoke the Python solver or only open existing `annotation.json` files.
- [ ] Decide whether the app should bundle a Python environment eventually or require the user to configure one.
- [ ] Decide whether masks should be stored as PNG files, embedded in a project file, or both.
- [ ] Decide which operating system is the primary packaging target after Linux/Wayland development.

---

## Future Work

- Add residual diagnostics view: top outliers sorted by residual length, click residual vector to inspect the match, threshold highlighting, center RMS vs edge RMS, residual vs radius, TPS usable/rejected control distribution, and control-point coverage bbox/ratios.
- Wire GPUI match edits to a Python residual/TPS recompute command.
- Add full project files that bundle image paths, annotation data, mask path, style settings, and export settings.
- Add batch mode after the single-image workflow is stable.
- Add richer star catalog and constellation-label options.
- Add manual star-pair creation for difficult images.
- Add horizon/foreground-aware label placement.
- Add mask-aware overlay composition: white shows overlay, black hides overlay, with optional feathering and inversion.
- Add mask editing in GPUI with polygon selection and brush add/erase tools.
- Add SVG/PDF vector overlay export.
- Add richer color-management support and ICC preservation controls.
- Add GPU-accelerated preview if CPU rendering becomes too slow.
- Explore a full Rust solver only if Python packaging or performance becomes the primary product risk.
- Explore PyO3 acceleration for projection/TPS math only after profiling and golden tests exist.
- Explore richer embedded terminal or subprocess progress panes if the GPUI app later invokes long-running solver commands directly.
