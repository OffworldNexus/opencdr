# Lessons

Non-obvious traps and their fixes, appended by `expert` and `researcher`. Read before touching the area. Newest last.

## Seeded at bootstrap

- **First crate:** Cargo rejects `members = ["crates/*"]` while `crates/` is empty, so the workspace starts with `members = []`. The epic that creates the first crate switches it to `["crates/*"]`, commits `Cargo.lock` (the Makefile uses `--locked`) and adds `[lints] workspace = true` to each crate. Each crate also inherits every `[workspace.package]` field (`version`, `edition`, `rust-version`, `license`, `repository`, `publish`), otherwise Cargo warns about unused fields.
- **Gates that are not wired:** `make cve`, `budgets`, `e2e-hosts`, `fuzz` and `wasm` print `NOT WIRED` until `scripts/<name>.sh` exists; `make wiring` fails while any is missing. A wired gate must fail when it ran zero tests.
- **Corpus files are never opened by hand:** only `make cve` and the fuzz targets touch them (AGENTS.md rule 9).
- **No `python`/`python3`/`pip`:** use `uv run --no-project` and `uvx --offline`.
