# CVE regression corpus

Inert reproducers of past attacks, one folder per entry: `corpus/<class>/<id>/{cve.toml,gen.py}`. Fuzz crashes
live under `corpus/fuzz/`. The manifest schema, the outcome oracle and the inert-reproducer rules are in skill
`cve-corpus` (`.opencode/skills/cve-corpus/SKILL.md`). Licences and LFS: `CONTRIBUTING.md`, "Test inputs and Git LFS".

## Rules

- **Everything under `corpus/` is Git LFS, except text files** (the types listed in `.gitattributes`, at most
  64 KiB each). Routing is by pattern, so `corpus/fuzz/` crashes with no extension are LFS too.
- **The generator is the source of truth.** `gen.py` is deterministic, stdlib first (any library is pinned exactly in its PEP 723 header); run it with
  `uv run --no-project`.
- **The sha256 comparison with the manifest happens once the `cve` gate is wired.** Until then `make cve` is a
  stub and nothing compares hashes; do not rely on it yet.
- **`make cve` never passes with zero entries.** It depends on `make inputs-check` (the Git LFS pointer check).
  Every reader of a fixture (the cve ledger, each host suite) calls `scan()` from `tools/lfs_check.py` before it opens one.
- **Never hand-edit a committed LFS file.** Regenerate it from `gen.py`.
- **Re-commit only when a generator changes.** Every new version of an LFS file costs storage again.
- **Inert, and never opened by hand.** Only `make cve` and the fuzz targets open these files. No viewer,
  converter or browser.

`make guard` refuses a plain file over 64 KiB here, and a Git LFS file that was stored as raw bytes. Check for
pointer files with `uv run --no-project tools/lfs_check.py corpus`; the fix is `git lfs install --local && git lfs pull`.
