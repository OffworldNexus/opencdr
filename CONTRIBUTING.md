# Contributing

Read `AGENTS.md` (engineering charter) and `ARCHITECTURE.md` before you change code.

## Test inputs and Git LFS

### Set up first

1. Install Git LFS from your package manager, then check it: `git lfs version` must print a version.
2. Once per machine, before you clone: `git lfs install`. Then clone as usual.
3. Already cloned? Run `git lfs install --local && git lfs pull` in the clone. That is also the fix whenever a
   check reports a Git LFS pointer file.

`GIT_LFS_SKIP_SMUDGE=1` makes git skip the download: each input is checked out as a ~130-byte pointer text, and
tests that read it fail. `uv run --no-project tools/lfs_check.py tests/inputs` names the first pointer it finds.

### What goes to Git LFS

Everything under `corpus/` and `tests/inputs/` is Git LFS, except the text types that `.gitattributes` resets
to plain git: `*.md`, `*.toml`, `*.py`, `*.txt`, `*.json`, `*.yaml`, `*.yml`, `*.sh` and `*.rs`. Text stays plain
git and must be at most 64 KiB. Routing follows the pattern in `.gitattributes`, not the file's contents, so a
new extension under those folders is Git LFS until it is listed as text.

### Add an input

1. Write the generator first: `gen.py`, stdlib first (a library only where the stdlib cannot write the format, pinned exactly in its PEP 723 header), deterministic, no network. It is the source of truth.
2. Run it to produce the file, then record the file's `sha256` in its manifest entry.
3. Commit the generator, the manifest and the file together. A text file stays plain git (64 KiB at most).
4. Never hand-edit a committed LFS file. Re-commit it only when its generator changes, because every new version
   costs storage again.
5. Run `make guard` before you commit. Corpus reproducers stay inert: see skill `cve-corpus`.

### Gates

- `make guard` refuses a file over 5 MiB unless it is Git LFS-tracked under `corpus/` or `tests/inputs/` (an LFS
  file is then checked against the 8 MiB per-file cap, and all LFS files together against the 1 GiB total cap; see docs/testing/TEST-INPUTS-BUDGET.md). It also refuses a plain file over 64 KiB
  under those folders, and an LFS file whose index entry is not a valid Git LFS pointer (raw bytes or a malformed pointer, committed or staged). Index entries are judged from the Git index.
  A staged file is sized from its index blob, so
  deleting or shrinking it after `git add` does not help.
- On a clean checkout `make guard` judges only the index entries under `corpus/` and `tests/inputs/`. The 5 MiB,
  `.env`, `.wasm` and banned-extension checks apply to staged and untracked files and to those entries; committed
  files elsewhere are not re-judged (CI's fast-check covers the two LFS folders only).
- `uv run --no-project tools/lfs_check.py corpus tests/inputs` refuses Git LFS pointer files.

### Licence rules

Every input comes from one of three sources:

1. **Self-made:** you created it, or its generator, and you hold the rights.
2. **CC0 or public domain:** no attribution is needed; name the source in the manifest.
3. **Permissive licence with its text:** MIT, BSD, Apache-2.0, ISC or Zlib. Commit the licence text next to the file and put the source URL in the manifest.

OpenCDR is Apache-2.0 and must stay usable in closed-source products. Copyleft (GPL, LGPL, AGPL, CC BY-SA),
non-commercial (CC NC) and unknown licences never enter the repository, even as test inputs.
