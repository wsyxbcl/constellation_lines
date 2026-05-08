#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'USAGE'
Usage:
  scripts/constellation_gpui.sh --raw RAW --image IMAGE --output-dir DIR --focal-length-mm MM [options]

Runs the preview workflow:
  1. Python solver writes annotation.json
  2. Rust renderer writes composite.png and overlay.png
  3. GPUI app opens the image and annotation

Required:
  --raw PATH                 RAW or linear TIFF input used for solving
  --image PATH               Render JPEG/PNG with identical geometry
  --output-dir DIR           Directory for annotation and exports
  --focal-length-mm VALUE    Lens focal length for the solver

Options:
  --python-bin PATH          Python interpreter (default: python)
  --k VALUE                  Projection k value (default: 1)
  --solve-size VALUE         Solver resize size (default: 1000)
  --sensor NAME              full_frame or apsc (default: full_frame)
  --pixel-size-mm VALUE      Explicit pixel size override
  --line-width-px VALUE      Initial CLI render line width (default: 2.0)
  --line-opacity VALUE       Initial CLI render line opacity (default: 0.8)
  --enable-tps               Enable Python TPS correction attempt
  --skip-solve               Reuse existing annotation.json
  --skip-render              Skip initial render_cli composite/overlay
  --no-gui                   Do not launch GPUI after solving/rendering
  -h, --help                 Show this help

Outputs:
  DIR/annotation.json
  DIR/composite.png
  DIR/overlay.png
  DIR/gpui-composite.png     Written by GPUI Export
  DIR/gpui-overlay.png       Written by GPUI Export
  DIR/gpui-style.json        Written by GPUI Export
USAGE
}

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

PYTHON_BIN="${PYTHON_BIN:-python}"
RAW=""
IMAGE=""
OUTPUT_DIR=""
FOCAL_LENGTH_MM=""
K="1"
SOLVE_SIZE="1000"
SENSOR="full_frame"
PIXEL_SIZE_MM=""
LINE_WIDTH_PX="2.0"
LINE_OPACITY="0.8"
ENABLE_TPS=0
SKIP_SOLVE=0
SKIP_RENDER=0
NO_GUI=0

while [[ $# -gt 0 ]]; do
  case "$1" in
    --raw)
      RAW="${2:-}"
      shift 2
      ;;
    --image)
      IMAGE="${2:-}"
      shift 2
      ;;
    --output-dir)
      OUTPUT_DIR="${2:-}"
      shift 2
      ;;
    --focal-length-mm)
      FOCAL_LENGTH_MM="${2:-}"
      shift 2
      ;;
    --python-bin)
      PYTHON_BIN="${2:-}"
      shift 2
      ;;
    --k)
      K="${2:-}"
      shift 2
      ;;
    --solve-size)
      SOLVE_SIZE="${2:-}"
      shift 2
      ;;
    --sensor)
      SENSOR="${2:-}"
      shift 2
      ;;
    --pixel-size-mm)
      PIXEL_SIZE_MM="${2:-}"
      shift 2
      ;;
    --line-width-px)
      LINE_WIDTH_PX="${2:-}"
      shift 2
      ;;
    --line-opacity)
      LINE_OPACITY="${2:-}"
      shift 2
      ;;
    --enable-tps)
      ENABLE_TPS=1
      shift
      ;;
    --skip-solve)
      SKIP_SOLVE=1
      shift
      ;;
    --skip-render)
      SKIP_RENDER=1
      shift
      ;;
    --no-gui)
      NO_GUI=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      printf 'constellation_gpui: unknown argument: %s\n' "$1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

if [[ -z "$RAW" || -z "$IMAGE" || -z "$OUTPUT_DIR" ]]; then
  printf 'constellation_gpui: --raw, --image, and --output-dir are required\n' >&2
  usage >&2
  exit 2
fi

if [[ "$SKIP_SOLVE" -eq 0 && -z "$FOCAL_LENGTH_MM" ]]; then
  printf 'constellation_gpui: --focal-length-mm is required unless --skip-solve is used\n' >&2
  usage >&2
  exit 2
fi

mkdir -p "$OUTPUT_DIR"

ANNOTATION_OUTPUT="$OUTPUT_DIR/annotation.json"
COMPOSITE_OUTPUT="$OUTPUT_DIR/composite.png"
OVERLAY_OUTPUT="$OUTPUT_DIR/overlay.png"

if [[ "$SKIP_SOLVE" -eq 0 ]]; then
  solve_args=(
    -m solver_pipeline solve
    "$RAW"
    "$IMAGE"
    --focal-length-mm "$FOCAL_LENGTH_MM"
    --k "$K"
    --solve-size "$SOLVE_SIZE"
    --sensor "$SENSOR"
    --output "$ANNOTATION_OUTPUT"
  )
  if [[ -n "$PIXEL_SIZE_MM" ]]; then
    solve_args+=(--pixel-size-mm "$PIXEL_SIZE_MM")
  fi
  if [[ "$ENABLE_TPS" -eq 1 ]]; then
    solve_args+=(--enable-tps)
  fi
  PYTHONPATH="$ROOT_DIR/python" "$PYTHON_BIN" "${solve_args[@]}"
elif [[ ! -f "$ANNOTATION_OUTPUT" ]]; then
  printf 'constellation_gpui: --skip-solve requested but annotation is missing: %s\n' "$ANNOTATION_OUTPUT" >&2
  exit 1
fi

if [[ "$SKIP_RENDER" -eq 0 ]]; then
  cargo run --manifest-path "$ROOT_DIR/Cargo.toml" -p render_cli -- render \
    --image "$IMAGE" \
    --annotation "$ANNOTATION_OUTPUT" \
    --output "$COMPOSITE_OUTPUT" \
    --overlay-output "$OVERLAY_OUTPUT" \
    --line-width-px "$LINE_WIDTH_PX" \
    --line-opacity "$LINE_OPACITY"
fi

printf 'annotation: %s\n' "$ANNOTATION_OUTPUT"
printf 'composite: %s\n' "$COMPOSITE_OUTPUT"
printf 'overlay: %s\n' "$OVERLAY_OUTPUT"
printf 'gpui export dir: %s\n' "$OUTPUT_DIR"

if [[ "$NO_GUI" -eq 0 ]]; then
  cargo run --manifest-path "$ROOT_DIR/Cargo.toml" -p app_gpui -- \
    --image "$IMAGE" \
    --annotation "$ANNOTATION_OUTPUT" \
    --output-dir "$OUTPUT_DIR"
fi
