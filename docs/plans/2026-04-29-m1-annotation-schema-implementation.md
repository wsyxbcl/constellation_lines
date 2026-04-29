# M1 Annotation Schema Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Implement `annotation.json` v0.1 schema types, fixture roundtrip tests, a basic Rust validator, and a lightweight Python fixture helper.

**Architecture:** Rust `annotation_schema` owns the typed serde contract and `validate_basic()`. Python `solver_pipeline.annotation` emits the same fixture-level shape using plain dictionaries and a shared `SCHEMA_VERSION` constant. Cross-language consistency is guarded by the committed fixture and matching tests, without Python shelling out to Cargo.

**Tech Stack:** Rust 2021, serde, serde_json, Python standard library, pytest.

---

## File Structure

- Modify `crates/annotation_schema/Cargo.toml`: add `serde` and `serde_json`.
- Replace `crates/annotation_schema/src/lib.rs`: define schema types, enums, `SCHEMA_VERSION`, `AnnotationError`, and `AnnotationDocument::validate_basic()`.
- Create `examples/fixtures/minimal_annotation.json`: v0.1 fixture with mask/style present.
- Create `python/solver_pipeline/annotation.py`: Python `SCHEMA_VERSION`, `build_minimal_annotation()`, and `write_annotation_json()`.
- Modify `python/solver_pipeline/__init__.py`: export `SCHEMA_VERSION`.
- Create `python/tests/test_annotation.py`: Python helper tests.
- Modify `ROADMAP.md`: mark M1 implementation and verification complete after checks pass.

## Task 1: Rust Fixture And Roundtrip Tests

- [ ] **Step 1: Add a failing Rust test module in `crates/annotation_schema/src/lib.rs`**

The test should reference `AnnotationDocument`, `SCHEMA_VERSION`, and `validate_basic()` before they exist:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    const MINIMAL_FIXTURE: &str = include_str!("../../../examples/fixtures/minimal_annotation.json");

    #[test]
    fn parses_fixture_and_roundtrips() {
        let document: AnnotationDocument = serde_json::from_str(MINIMAL_FIXTURE).unwrap();
        document.validate_basic().unwrap();
        assert_eq!(document.schema_version, SCHEMA_VERSION);
        assert_eq!(document.image.width_px, 1000);
        assert_eq!(document.image.height_px, 667);
        assert_eq!(document.image.coordinate_frame, CoordinateFrame::RenderImageTopLeftPx);
        assert_eq!(
            document.mask.as_ref().unwrap().semantics,
            MaskSemantics::WhiteShowsOverlayBlackHidesOverlay
        );
        assert!(document.constellations.lines[0].points_px.len() >= 2);

        let serialized = serde_json::to_string_pretty(&document).unwrap();
        let reparsed: AnnotationDocument = serde_json::from_str(&serialized).unwrap();
        reparsed.validate_basic().unwrap();
    }
}
```

- [ ] **Step 2: Add `examples/fixtures/minimal_annotation.json`**

Use the fixture shape from the spec with `schema_version` `0.1.0`, image dimensions `1000 x 667`, typed `ptgui_fisheye` parameters, one line, one match, diagnostics, mask, and style.

- [ ] **Step 3: Run Rust tests**

Run: `cargo test -p annotation_schema`

Expected: FAIL because schema types and serde dependencies are missing.

## Task 2: Rust Schema Implementation

- [ ] **Step 1: Add dependencies**

Add to `crates/annotation_schema/Cargo.toml`:

```toml
serde = { version = "1", features = ["derive"] }
serde_json = "1"
```

- [ ] **Step 2: Implement schema types**

Define the required structs/enums with serde derives and `#[serde(rename_all = "snake_case")]` for enums. Do not use `deny_unknown_fields`.

- [ ] **Step 3: Implement `validate_basic()`**

Return a small `AnnotationError` enum for invalid schema version, invalid dimensions, and too-few line points.

- [ ] **Step 4: Run Rust tests**

Run: `cargo test -p annotation_schema`

Expected: PASS.

## Task 3: Additional Rust Validation Tests

- [ ] **Step 1: Add tests for optional mask/style, unknown enum failures, tolerated extra fields, and basic validation failures**

Tests should verify:

- an annotation without `mask` and `style` validates;
- invalid enum values fail serde parsing;
- extra fields on ordinary objects are tolerated;
- a line with fewer than two points fails `validate_basic()`;
- zero image width fails `validate_basic()`;
- an unsupported `schema_version` fails `validate_basic()`.

- [ ] **Step 2: Run Rust tests**

Run: `cargo test -p annotation_schema`

Expected: PASS.

## Task 4: Python Helper Tests First

- [ ] **Step 1: Create `python/tests/test_annotation.py`**

Tests should import `SCHEMA_VERSION`, `build_minimal_annotation`, and `write_annotation_json`, then assert:

- generated document has `schema_version == SCHEMA_VERSION`;
- generated document contains required top-level keys;
- generated `projection.parameters` contains `focal_length_mm`, `k`, and `pixel_size_mm`;
- generated `diagnostics.residual_vectors` is a list;
- writing JSON produces parseable JSON.

- [ ] **Step 2: Run Python tests**

Run: `PYTHONPATH=python python -m pytest python`

Expected: FAIL because `solver_pipeline.annotation` does not exist yet.

## Task 5: Python Helper Implementation

- [ ] **Step 1: Create `python/solver_pipeline/annotation.py`**

Implement `SCHEMA_VERSION = "0.1.0"`, `build_minimal_annotation()`, and `write_annotation_json(path, annotation)` using only the Python standard library.

- [ ] **Step 2: Export version from `python/solver_pipeline/__init__.py`**

Import `SCHEMA_VERSION` from `.annotation` and keep package import lightweight.

- [ ] **Step 3: Run Python tests**

Run: `PYTHONPATH=python python -m pytest python`

Expected: PASS.

## Task 6: Roadmap And Full Verification

- [ ] **Step 1: Update `ROADMAP.md`**

Mark M1 schema, fixture, Rust tests, and Python helper tests complete. Add verification notes with exact commands.

- [ ] **Step 2: Run full verification**

```bash
cargo fmt --all -- --check
cargo test --workspace
PYTHONPATH=python python -m pytest python
```

Expected: all pass.

- [ ] **Step 3: Commit**

```bash
git add ROADMAP.md Cargo.toml Cargo.lock crates/annotation_schema examples/fixtures/minimal_annotation.json python docs/plans/2026-04-29-m1-annotation-schema-implementation.md
git commit -m "feat: add annotation schema v0.1"
```
