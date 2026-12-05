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

Generated inputs come from the modules in `tests/inputs/gen/` (see its README). Corpus reproducers are a different
path: start from the scaffold in `corpus/image/README.md`.

1. Write the generator module in `tests/inputs/gen/`: stdlib first (a library only where the stdlib cannot write the
   format, pinned exactly in its PEP 723 header), deterministic, no network. It is the source of truth.
2. Register the module in `tests/inputs/gen/build.py`: import it, add its `items()` to `collect()`, and add the
   per-format count to `EXPECTED`. The build refuses to write anything when a count differs from `EXPECTED`.
3. Run `uv run --no-project tests/inputs/gen/build.py`. It writes the files and each format directory's
   `provenance.toml`.
4. Never hand-edit a `sha256`, a `bytes` value or a manifest. They come from the bytes the build wrote, and
   `manifest_check` fails when they differ.
5. Commit the generator, the registration, the manifest and the file together. A text file stays plain git (64 KiB at
   most).
6. Never hand-edit a committed LFS file. Re-commit it only when its generator changes, because every new version
   costs storage again.
7. Run `make guard` before you commit. Corpus reproducers stay inert: see skill `cve-corpus` and `corpus/image/README.md`.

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
- `uv run --no-project tools/manifest_check.py tests/inputs` checks every provenance manifest against the tree. It exits
  1 on violations, each naming the entry and the field, and 2 when it cannot run.

### Add a wild file

Wild files are real third-party inputs under `tests/inputs/wild/`. Finish each step before the next.

1. Choose a licence from the allow-list in `tests/inputs/wild/README.md` (`Self-made` is refused for wild files).
   Commit its text as a plain-text file under `tests/inputs/wild/licenses/`.
2. Record the source in `tests/inputs/wild/NOTICE.md`: origin URL, licence and attribution.
3. Check the structure with `uv run --no-project tools/chunk_dump.py <file>`. It prints PNG chunk types, JPEG marker
   names, WebP RIFF chunk names and ICC tag names, each with its byte length. It never prints a value, a keyword, a text
   or an identifier. To decide whether a text chunk may be allow-listed, read its value in a scratch session only, and
   never copy it into the repository. Record each removed chunk as `{chunk, bytes}` in `privacy_removed`, never its
   value. Keep allow-listed chunks in `metadata_allowlist` with a reason. A file that shows an identifiable person is
   rejected.
   **Byte-copy stripping:** copy the file's bytes and drop only the chunks or segments to remove. PNG: drop the whole
   chunk (length, type, data and CRC). Every remaining chunk keeps its own CRC, because a chunk's CRC covers only its
   own type and data, so nothing is recomputed. JPEG: drop the APPn segments (except APP0, APP2 and APP14), COM and the
   listed segments; the scan data is copied unchanged. WebP: drop the EXIF and XMP chunks, clear their VP8X flag bits
   and rewrite the RIFF size. Then decode the original and the stripped file with the pinned decoder and require
   identical pixels for every frame.
4. Check it is valid and benign: it must decode cleanly with the decoder named in `decoded_by`, and it must be no
   exploit, crash trigger or malware. Corrupt or crash-class files go to `corpus/` instead.
5. Add one entry to the manifest of the file's format directory, `tests/inputs/wild/<format>/provenance.toml`. Create
   that manifest from `tests/inputs/wild/provenance.example.toml` with the first file of the format. Every key in the
   example is required; the example itself is never read. `name` is relative to `tests/inputs/` and starts with
   `wild/<format>/`; `licence_file` is relative to `tests/inputs/` and sits under `licenses/`.

6. Run `uv run --no-project tools/manifest_check.py tests/inputs` and `make guard`, then commit the file, its
   licence text, `NOTICE.md` and the manifest together. `uv run --no-project tools/package_check.py <artifact>` must
   stay clean on every artifact.

Rule for when `make cve` is wired: it reads `corpus/` only and never `tests/inputs/`. Wild files carry `class = "wild"`.

### Licence rules

Every input comes from one of three sources:

1. **Self-made:** you created it, or its generator, and you hold the rights.
2. **CC0 or public domain:** no attribution is needed; name the source in the manifest.
3. **Permissive licence with its text:** MIT, BSD, Apache-2.0, ISC, Zlib or the PNG Reference Library License v2. Commit the licence text next to the file and put the source URL in the manifest. Two named redistribution grants are accepted too: `PngSuite Licence` (the PngSuite test images, Willem van Schaik) and `ICC no-change grant` (color.org and Pillow ICC profiles, which must stay unchanged: `modified = false`, enforced by `tools/manifest_rules.py`).

OpenCDR is Apache-2.0 and must stay usable in closed-source products. Copyleft (GPL, LGPL, AGPL, CC BY-SA),
non-commercial (CC NC) and unknown licences never enter the repository, even as test inputs.
