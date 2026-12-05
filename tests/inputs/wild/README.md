# Wild test inputs

Real third-party files (images and colour profiles) that the decoders must handle, kept as Git LFS media with
their provenance. `NOTICE.md` names every source. Each wild file gets one `[[file]]` entry in `provenance.toml`
in this folder; that manifest is created together with the first wild file, so until then this folder holds
only these documents.

## Rules

- **Licence allow-list only:** CC0 1.0 Universal, Public Domain, PNG Reference Library License v2, MIT,
  BSD-2-Clause, BSD-3-Clause, Apache-2.0, ISC, Zlib. `Self-made` is refused for wild files. The licence text is
  a plain-text file under `licenses/` in this folder, named by `licence_file` relative to `tests/inputs/`.
- **Privacy stripping:** dump the metadata first, strip what is not allow-listed, and record each removed chunk as
  `{chunk, bytes}` in `privacy_removed`. Never store a removed value. A file that shows an identifiable person is
  rejected, not stripped.
- **Valid and benign only:** no exploit, crash trigger, malware, or content that contacts the network. Corrupt or
  crash-class files go to `corpus/`, never here.
- **Never read by `make cve`:** once the gate is wired, it reads `corpus/` only. Wild entries carry `class = "wild"`.
- **Never published:** nothing under `tests/inputs/` enters a wheel, npm package or crate.
  `uv run --no-project tools/package_check.py <artifact>` checks that.
- **Checked:** `uv run --no-project tools/manifest_check.py tests/inputs` must pass before a wild file is committed.

Steps to add a file: CONTRIBUTING.md, "Add a wild file". Spec: `docs/research/test-inputs.md`, sections 6 to 8.
