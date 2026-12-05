# Test inputs

Real files that the pipeline tests read, grouped by format (for example `valid/png/`). They are
inert fixtures: no test or agent opens one by hand.

## Rules

- **Everything here is Git LFS, except text files** (the types `.gitattributes` resets, at most 64 KiB each).
  Routing is by pattern. The manifest carries the sha256 of each LFS file.
- **The generator is the source of truth.** `gen.py` is deterministic, stdlib first (any library is pinned exactly in its PEP 723 header); run it with
  `uv run --no-project`.
- **Never hand-edit a committed LFS file.** Regenerate it from `gen.py`.
- **Re-commit only when a generator changes.** Every new version of an LFS file costs storage again.
- **Real bytes only.** `uv run --no-project tools/lfs_check.py tests/inputs` fails on a pointer file;
  fix it with `git lfs install --local && git lfs pull`.

Licences and the contribution steps: `CONTRIBUTING.md`, "Test inputs and Git LFS".

Third-party files live in `wild/` and have their own rules and steps: `wild/README.md`, and `CONTRIBUTING.md`,
"Add a wild file". `uv run --no-project tools/manifest_check.py tests/inputs` checks every manifest against the tree.
