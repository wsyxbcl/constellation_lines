# Fixtures

This directory is reserved for small reproducible fixtures used by schema,
geometry, rendering, and solver tests.

Preferred fixture shape:

- tiny render images that can be committed;
- `annotation.json` files with explicit coordinate spaces and units;
- optional masks such as `sky_mask.png`;
- expected renderer outputs only when they are small and deterministic enough for
  smoke tests.

Large private RAW/JPEG pairs should stay outside this directory unless they are
explicitly approved for the repository.
