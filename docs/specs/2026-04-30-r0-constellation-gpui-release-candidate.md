# R0 Constellation GPUI Release Candidate Design

## Summary

R0 prepares the current `constellation-gpui` branch as a usable preview release.
The focus is not new rendering or solver features. The focus is a coherent
single-image workflow that hides the Python/Rust split from users as much as
possible.

The release name for this branch is `constellation-gpui`.

## Goals

- Provide one user-facing script for the common workflow:
  `solve -> render initial outputs -> open GPUI`.
- Keep Python solving and Rust rendering separated internally by `annotation.json`.
- Make README user-facing and workflow-first.
- Record release limitations clearly.
- Keep existing developer tests and smoke checks intact.
- Avoid deleting legacy prototype files until their data/code dependencies are
  audited.

## Non-Goals

- Do not package platform installers in R0.
- Do not bundle Python dependencies.
- Do not launch the solver from inside GPUI in R0.
- Do not add mask support.
- Do not refit TPS in Rust.
- Do not remove legacy prototype files in the same pass as workflow integration.

## User Workflow

Primary command:

```bash
scripts/constellation_gpui.sh \
  --raw /path/to/input.ARW \
  --image /path/to/render.jpg \
  --output-dir /tmp/constellation-gpui-run \
  --focal-length-mm 21 \
  --enable-tps
```

The command writes:

```text
annotation.json
composite.png
overlay.png
gpui-composite.png
gpui-overlay.png
gpui-style.json
```

The first three are initial CLI outputs. The `gpui-*` files are written when the
user exports from GPUI.

## Dependency Notes

R0 assumes the user provides:

- a Python environment with the solver dependencies installed;
- Rust/Cargo available locally;
- a Linux desktop session that can open GPUI.

The script accepts `--python-bin` so users can point at `py312/bin/python` or a
venv-specific interpreter.

## Limitations

- RAW and render image must share geometry.
- Existing source images are never modified.
- GPUI opens existing solved annotations; it does not solve images itself.
- Advanced Match Inspector does not refit TPS.
- Color profiles and source metadata are not preserved in PNG exports.
