# CVE regression corpus

- `make cve`: validate the manifests and curated rows, print the ledger, regenerate its section of `docs/testing/CVE-COVERAGE.md` (run from the repository root).
- `make cve ARGS=--check`: fail if that page is stale; writes nothing.
- `make cve ARGS=--release`: fail while any in-scope row is `planned` or the outcome oracle is not wired.

Skill `cve-corpus` holds the rules; the rows are in `docs/testing/CVE-COVERAGE.md`.

## Layout

```text
corpus/<class>/<id>[-<variant>]/
  cve.toml     manifest
  gen.py       deterministic generator (stdlib only, run with uv run --no-project)
corpus/fuzz/<crate>/   minimized fuzz crashes, kept forever
```

`<class>` is image, pdf, audio, video or container. `<id>` is the Id cell of a curated row; `<variant>` is one entry of that row's `variants:` and is omitted when the row has none.

## Manifest (`cve.toml`)

Required: `id`, `class`, `title`, `affected`, `sources` (at least one http(s) URL, one of them in the row's Source cell), `bug_class` (the row's Class cell), `reproducer` (`generator`, `fixture` or `structural-analogue`), `expect` (`rejected`, `disarmed` or `either`), `canary`, `must_not_contain`, `max_memory_mb`, `max_fuel`.

Optional: `variant`, `analogue_note` (required for `structural-analogue`), `must_contain` (non-empty requires `expect = "disarmed"`).

Manifests are read as TOML only: symlinks are refused, a file is capped at 64 KiB.

## Inert rule

- Structure, not weapons: the payload is a unique ASCII canary, never shellcode, a working exploit or interpreter code.
- Deterministic: no network, no unseeded randomness; committed fixtures stay at or under 64 KiB.
- Never opened by hand: only `make cve` and the fuzz targets read these files.

## Exit codes

| Exit | Meaning |
|---|---|
| 0 | ok |
| 1 | gate or validation failure: a problem, `--check` drift, `--release`, a broken link |
| 2 | usage error |

`make` prints `Error 1` and exits 2 when a gate fails. To see the script's own code, run `bash scripts/cve.sh --release`.

Errors read `CODE path: message`. Codes are defined in `scripts/cve_model.py`, `scripts/cve_manifests.py`, `scripts/cve_ledger.py` and `scripts/cve_links.py`.

## Status

- A `planned` row is `covered` when every variant it lists (or its single no-variant case) has a valid manifest with that Id. `covered` means a manifest is present and valid; the outcome oracle is NOT WIRED.
- A class is `covered` only with at least one covered row and no planned row. A class whose rows are all `not-applicable` or deferred is `n/a`.
- Rows with a reason starting `deferred past M1 (#66):` are RAW only and are excluded from `--release`.
- `--release` needs the image class to have covered rows, no planned rows, and an injected oracle runner. An empty `scripts/cve_oracle.sh` does not wire it.

## Other gates

- `make cve-check` is what `make check` runs: verify the page, never rewrite it.
- `make cve-links` checks each Source URL over the network. It is the only network step and writes nothing.
