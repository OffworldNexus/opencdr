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

### Add a wild file

Wild files are real third-party inputs under `tests/inputs/wild/`. Finish each step before the next.

1. Choose a licence from the allow-list in `tests/inputs/wild/README.md` (`Self-made` is refused for wild files).
   Commit its text as a plain-text file under `tests/inputs/wild/licenses/`.
2. Record the source in `tests/inputs/wild/NOTICE.md`: origin URL, licence and attribution.
3. Dump the metadata by hand, because no dump tool exists yet: list the PNG text and time chunks, the JPEG APP
   segments and the ICC text tags. Record each removed chunk as `{chunk, bytes}` in `privacy_removed`, never its
   value. Keep allow-listed chunks in `metadata_allowlist` with a reason. A file that shows an identifiable person
   is rejected.
4. Check it is valid and benign: it must decode cleanly with the decoder named in `decoded_by`, and it must be no
   exploit, crash trigger or malware. Corrupt or crash-class files go to `corpus/` instead.
5. Add one entry to `tests/inputs/wild/provenance.toml`, copied from `tests/inputs/wild/provenance.example.toml`. Every
   key in the example is required; the example itself is never read. `name` is relative to `tests/inputs/` and
   starts with `wild/`; `licence_file` is relative to `tests/inputs/` and sits under `licenses/`.

6. Run `uv run --no-project tools/manifest_check.py tests/inputs` and `make guard`, then commit the file, its
   licence text, `NOTICE.md` and the manifest together. `uv run --no-project tools/package_check.py <artifact>` must
   stay clean on every artifact.

Rule for when `make cve` is wired: it reads `corpus/` only and never `tests/inputs/`. Wild files carry `class = "wild"`.

### Licence rules

Every input comes from one of three sources:

1. **Self-made:** you created it, or its generator, and you hold the rights.
2. **CC0 or public domain:** no attribution is needed; name the source in the manifest.
3. **Permissive licence with its text:** MIT, BSD, Apache-2.0, ISC, Zlib or the PNG Reference Library License v2. Commit the licence text next to the file and put the source URL in the manifest.

OpenCDR is Apache-2.0 and must stay usable in closed-source products. Copyleft (GPL, LGPL, AGPL, CC BY-SA),
non-commercial (CC NC) and unknown licences never enter the repository, even as test inputs.
