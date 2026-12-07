---
name: Host standards (Python & Node)
description: Mandatory before writing or reviewing the Python host (`hosts/python`), the Node host (`hosts/node`), or any script in `tools/`, `scripts/`, `corpus/` generators. Covers thin-host rules, identical API shape and results across Rust/Python/Node, `uv` execution, dependency minimalism and lint/test commands.
---

# Host standards (Python & Node)

OpenCDR runs in three hosts: Rust (`opencdr-host`, `opencdr-cli`), Python (`hosts/python`, PyPI `opencdr`) and Node (`hosts/node`, npm `opencdr`). Each host does the same four things: **instantiate** the VMs under `Limits`, **pump** bytes in and IR frames across, **verify** (through the single shared verifier — see the ABI decision in `docs/VISION.md`), and **return** a typed result. Nothing else.

```mermaid
flowchart LR
  app["your app"] --> api["disarm(input, policy)"]
  api --> host["thin host<br/>limits · pump · typed result"]
  host --> d["decoder VM"]
  host --> v{{"verifier (shared)"}}
  host --> e["encoder VM"]
```

## 1. Thin hosts, identical results

1. **No policy logic in a host.** Policy validation, limit arithmetic, resource models, the reject taxonomy and the verifier are implemented once (Rust, shared as native code or WASM per the accepted design) and *used* by every host. A host that re-implements a rule is a `[BLOCKER]`.
2. **Same API shape and vocabulary** on all three: `disarm(input, policy) -> Disarmed | Rejected`, `budget(kind, features)`, the same policy keys (idiomatic casing only), the same metadata modes, the same reject codes. Rejections are typed values/exceptions carrying the stable code, never bare strings.
3. **Byte-identical output.** For the same input and policy, every host returns the same bytes and the same rejection. `make e2e-hosts` enforces it over the story inputs and the whole CVE corpus.
4. **Set the budgets on this host.** Memory ceiling before instantiation; CPU budget by fuel where the runtime supports it, otherwise a deadline with termination (the Node host's design is an open decision in `docs/VISION.md`). A host without an enforced CPU budget does not ship.
5. **Fresh VM per document**, closed on every path including exceptions; no module-level mutable state.

## 2. Python host (`hosts/python`)

- Runtime dependency: none. The package is a thin layer over one native extension, `opencdr._native` (pyo3, built by maturin from `hosts/python/Cargo.toml`); the WASM runtime lives inside the Rust host, not in a Python package. Python >= 3.12. Typed (`py.typed`): `Policy` takes keyword arguments only, typed by a `TypedDict`; results are `@dataclass(frozen=True, slots=True)` with a `status` field; `Literal` for closed sets; `pathlib.Path` for paths.
- Only usage errors raise (`UsageError`) and unexpected faults (`OpencdrError`); a refused document is a returned `Rejected` object. Every key is read in snake_case only.
- Wheels are not published yet (#35). From a checkout: `make modules`, then `uv sync --project hosts/python`; the host tests run `uv run --project hosts/python pytest hosts/python/tests` (`make host-test`, debug profile).
- Lint with `uvx ruff check hosts/python scripts/e2e` and `uvx ruff format --check hosts/python scripts/e2e`.

## 3. Node host (`hosts/node`)

- Zero runtime dependencies: the package is ESM over one N-API addon (`opencdr.node`, napi-rs, built by `scripts/node-addon.sh`); the WASM runtime lives inside the Rust host. Node >= 22. `index.d.ts` ships the types. Tests run with the built-in runner: `node --test hosts/node/test/*.test.js` (`make host-test`).
- The CPU budget is enforced by the Rust host (wasmtime fuel and the deadline), not by JavaScript. `disarm` runs on the libuv thread pool, so the JavaScript thread never runs a module. Never ship a host without that budget.
- The npm package carries the native addon per platform (release packaging is #35, not done): `npm i opencdr` needs no compiler once it is published. From a checkout: `make modules`, then `make node-addon`.

## 4. Repo tools, scripts and corpus generators (`tools/`, `scripts/`, `corpus/**/gen.py`)

- Always run via `uv`: **never** bare `python`, `python3` or `pip`. Standalone scripts use PEP 723 inline metadata and `uv run --no-project <script>`; stdlib only wherever possible so they run offline in milliseconds. Third-party test oracles (e.g. Pillow) go in the script's own `dependencies`.
- Corpus generators are deterministic, take no network and no unseeded randomness, write only to the path they are given, and never execute what they generate.
- Never invoke a system tool (viewer, converter, `gs`, `ffmpeg`, a browser) on a corpus file outside the harness.

## 5. Design & code quality

1. **Explicit composition & zero hidden globals.** Pass configuration, paths, runners and streams explicitly so tests use real components with real small files, not patches of our own code.
2. **DX-quality errors:** every message names **what** failed (stable code), **why** (limit/rule and its value) and **the exact flag/key that fixes it**; never input bytes or metadata values.
3. **Lint bar:** `uvx --offline ruff check <paths>` and `ruff format --check <paths>` (or `make py-lint`); never weaken a lint config to get green.
