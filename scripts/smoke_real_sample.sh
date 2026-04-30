#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

PYTHON_BIN="${PYTHON_BIN:-python}"
RAW="${RAW:-$ROOT_DIR/example/022A7236.CR3}"
IMAGE="${IMAGE:-$ROOT_DIR/example/022A7236.jpg}"
OUTPUT_DIR="${OUTPUT_DIR:-/tmp/constellation-lines-smoke}"
FOCAL_LENGTH_MM="${FOCAL_LENGTH_MM:-20.5}"
K="${K:-1}"
LINE_WIDTH_PX="${LINE_WIDTH_PX:-2.0}"
LINE_OPACITY="${LINE_OPACITY:-0.8}"

ANNOTATION_OUTPUT="$OUTPUT_DIR/annotation.json"
COMPOSITE_OUTPUT="$OUTPUT_DIR/composite.png"
OVERLAY_OUTPUT="$OUTPUT_DIR/overlay.png"

mkdir -p "$OUTPUT_DIR"

PYTHONPATH="$ROOT_DIR/python" "$PYTHON_BIN" -m solver_pipeline solve \
  "$RAW" \
  "$IMAGE" \
  --focal-length-mm "$FOCAL_LENGTH_MM" \
  --k "$K" \
  --output "$ANNOTATION_OUTPUT"

cargo run --manifest-path "$ROOT_DIR/Cargo.toml" -p render_cli -- render \
  --annotation "$ANNOTATION_OUTPUT" \
  --output "$COMPOSITE_OUTPUT" \
  --overlay-output "$OVERLAY_OUTPUT" \
  --line-width-px "$LINE_WIDTH_PX" \
  --line-opacity "$LINE_OPACITY"

printf 'annotation: %s\n' "$ANNOTATION_OUTPUT"
printf 'composite: %s\n' "$COMPOSITE_OUTPUT"
printf 'overlay: %s\n' "$OVERLAY_OUTPUT"
