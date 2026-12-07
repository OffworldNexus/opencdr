# CVE regression corpus

- `make cve`: validate every manifest and curated row, print the ledger, regenerate its section of `docs/testing/CVE-COVERAGE.md`.
- `make cve ARGS=--check`: fail if that page is stale; writes nothing.
- `make cve ARGS=--release`: fail while any in-scope row is `planned` or the outcome oracle is not wired.

Run them from the repository root. Inert fixtures, one folder per entry: `corpus/<class>/<slug>/{cve.toml,gen.py,<input>}`. Fuzz crashes live under `corpus/fuzz/`. The manifest schema, the outcome oracle and the inert-reproducer rules are in skill `cve-corpus` (`.opencode/skills/cve-corpus/SKILL.md`). Licences and LFS: `CONTRIBUTING.md`, "Test inputs and Git LFS".

## Rules

- **Everything under `corpus/` is Git LFS, except text files** (the types listed in `.gitattributes`, at most
  64 KiB each). Routing is by pattern, so `corpus/fuzz/` crashes with no extension are LFS too.
- **The generator is the source of truth.** `gen.py` is deterministic, stdlib first (any library is pinned exactly in its PEP 723 header); run it with
  `uv run --no-project`. A `reproducer = "generator"` entry without its `gen.py` is an error.
- **`make cve` never passes with zero entries.** It depends on `make inputs-check` (the Git LFS pointer check), and so does `make cve-check`.
  Every reader of a fixture (the cve ledger, each host suite) calls `scan()` from `tools/lfs_check.py` before it opens one.
- **Never hand-edit a committed LFS file.** Regenerate it from `gen.py`.
- **Re-commit only when a generator changes.** Every new version of an LFS file costs storage again.
- **Inert, and never opened by hand.** Only `make cve` and the fuzz targets open these files. No viewer,
  converter or browser.

## Manifest: required keys

Every entry has all of these; an entry missing one is an error and covers nothing.

- `rows`: the curated Refs it proves, `rows = ["P03", "J07"]` (at most 8). Refs are in `docs/testing/CVE-COVERAGE.md`. An unknown Ref, or a not-applicable or deferred one, is an error.
- `id`: a verified CVE id (a bare `CVE-YYYY-N` is fine), or a class slug. Every linked CVE row's Id must be this id or start with `<id>-`.
- `format`: one of `png`, `apng`, `jpeg`, `gif`, `webp`, `bmp`, `tiff`, or an identify-only format that is named and refused, never decoded: `jp2`, `j2k`, `cr2`, `cr3`, `crw`, `orf`, `rw2`, `raf`, `mrw`, `x3f`, `svg`. The `file` extension must match it: `.png` for png, `.apng` or `.png` for apng, `.jp2`, `.jpx`, `.jpm` or `.jph` for jp2, `.j2k`, `.j2c` or `.jpc` for j2k, the format's own extension for the vendor RAW formats and svg, `.jpg` or `.jpeg` for jpeg, `.gif`, `.webp`, `.bmp`, `.tif` or `.tiff`.
- `file`: the input, a plain name directly in the entry directory (not a symlink). `sha256` (64 lowercase hex) and `bytes` must match that file. The file is hashed in chunks and never decoded; its magic bytes are not checked, because hostile entries are malformed on purpose.

## Manifest: the optional `[policy]` table

An entry that must run under a particular Policy (for example IMG-4's metadata groups: the honest decoder
drops fields outside the groups, so the oracle needs the groups to tell a dropped field from a leak) adds a
`[policy]` table after the plain keys:

```toml
[policy]
metadata_groups = ["exif", "icc"]
metadata = "groups"
```

- **Flat and bounded.** Keys are lowercase setting names (`[a-z][a-z0-9_]*`, at most 64 characters, at most 32
  keys). A value is a bool, an integer (|n| at most 2^53), a printable string (at most 256 characters) or a list
  of at most 64 such strings. Nested tables, floats and dates are `CVE_MANIFEST_POLICY`; so is any other shape,
  and the message names the key when it is a valid setting name, never the value. A `policy` that is not a table is `CVE_MANIFEST_FIELD_TYPE`.
- **Meaning is not checked here.** The manifest layer does not know the policy keys (they belong to the policy
  crate), so a misspelt setting is caught by the oracle when it builds the Policy, not by `make cve`.
- **Without the table nothing changes.** `Manifest.policy` is then empty; the oracle runs the entry under the
  default Policy plus the manifest's ceilings, as before.
- **The oracle receives it.** The injected runner of `scripts/cve_ledger.py` gets `Analysis.manifests`, each
  `Manifest` carrying its read-only `policy` (lists as tuples). The skill `cve-corpus` schema is documented
  elsewhere and is not part of this change; it still needs the `policy` line (harness work).
- **A `[policy]` change is a loosening.** Adding or changing `[policy]` on an existing entry loosens its expectation: it is allowed only when the issue's `## Paths` and `## Goal` cover it. `[policy]` never relaxes `must_not_contain` or the canary, except for fields the policy keeps.

## Manifest: the optional typed rejection code

An identify entry (`family = "identify"`, `expect = "rejected"`) may assert the refusal code it must get, so the oracle checks the code and not only `rejected`:

```toml
family = "identify"
expect = "rejected"
expect_code = "unsupported-format"
expect_input_format = "jpeg2000"
```

- **Two flat keys from closed sets.** `expect_code` is `unsupported-format` or `unknown-format`. `expect_input_format` is one of `jpeg2000`, `cr2`, `crw`, `orf`, `rw2`, `raf`, `mrw`, `x3f`, `cr3`, `avif`, `heic`, `heif`, `svg` or `raw`, the names of `docs/design/images-ir.md` §4.3. They are not the `format` vocabulary: `jp2` and `j2k` both name `jpeg2000` here, so the two are never cross-checked.
- **The combinations are fixed.** `unsupported-format` needs `expect_input_format`. `unknown-format` forbids it, since that refusal carries no input format. `expect_input_format` alone is an error. Both keys need `family = "identify"` and `expect = "rejected"`: an `either` or `disarmed` entry cannot assert a rejection code. A violation is `CVE_MANIFEST_EXPECT_CODE`, and its message names the field, never the value. A value that is not a string is `CVE_MANIFEST_FIELD_TYPE`.
- **The oracle receives them.** `Manifest.expect_code` and `Manifest.expect_input_format` reach the injected runner of `scripts/cve_ledger.py`. Once an oracle runner is wired, a `Rejected` outcome's `code` (and `input_format`) must be asserted to equal them; when they are empty, the runner must assert no typed code, as before.
- **The identify entries carry them** (34 of 35 today), generated from `corpus/image/_lib/identify_codes.py`; the one without, `orf-iirs-little-endian`, waits on a guest bug. Every other entry lacks the keys, so each runs exactly as before. An entry that adds one tightens its expectation, which is never a loosening; it still needs its files in the issue's `## Paths`, like any change to an existing entry. Widening a closed set is a one-line change to `scripts/cve_expect_code.py`, plus the skill `cve-corpus`.

The directory name is a free slug (letters, digits, `.`, `_`, `-`). Directories beginning with `_` or `.` are tooling (`_lib/`) and are skipped, unless they hold a `cve.toml`, which is an error (`CVE_MANIFEST_HIDDEN`).

## How rows are covered

- A row with `variants:` is covered when, for each variant, a linked entry has `format` equal to it (case-insensitive).
  A linked entry whose `format` is in none of the variants of its linked rows is `CVE_MANIFEST_FORMAT_UNUSED`.
  A row without variants is covered by any linked entry. A partly covered row stays `planned`.
- Each linked CVE row must share at least one `sources` URL with the entry. Class rows need no overlap.
- `bug_class` is documentation: it does not link.
- **`covered` means linked and well-formed, not proven.** An entry is proven only when the outcome oracle runs it on
  every host. The oracle is NOT WIRED (`oracle: NOT WIRED (0 entries exercised)`), so `--release` fails with
  `CVE_ORACLE_NOT_WIRED` until an injected runner exists.
- A class is `covered` only with at least one covered row and no planned row; a class whose rows are all
  `not-applicable` or deferred is `n/a`. Deferred rows (`not-applicable: deferred past M1 (#66): …`, RAW only) never block a release.

## Exit codes

| Exit | Meaning |
|---|---|
| 0 | ok |
| 1 | gate or validation failure: a problem, `--check` drift, `--release`, a broken link |
| 2 | usage error |

`make` prints `Error 1` and exits 2 when a gate fails; `bash scripts/cve.sh --release` shows the script's own code.
Errors read `CODE path: message`, with the directory name escaped. Codes are defined in `scripts/cve_model.py`,
`scripts/cve_manifests.py`, `scripts/cve_policy.py`, `scripts/cve_ledger.py` and `scripts/cve_links.py`.

## Entries

| Folder | Entries | What |
|---|---|---|
| `image/` | 660 | Generic hostile families and past CVEs for PNG, APNG, JPEG, GIF, WebP, BMP and TIFF, plus inert identify-only inputs (JPEG 2000, vendor camera RAW, SVG prologues), 26,618,512 bytes of inputs. Layout, families, CVE table and gaps: `corpus/image/README.md`. Check drift with `uv run --no-project corpus/image/regen_check.py` |

`make guard` refuses a plain file over 64 KiB here, and a Git LFS file that was stored as raw bytes. Check for
pointer files with `uv run --no-project tools/lfs_check.py corpus`; the fix is `git lfs install --local && git lfs pull`.
