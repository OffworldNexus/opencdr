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

- Runtime dependency: only the WASM runtime binding (`wasmtime`), version-bounded; everything else is the standard library. Python >= 3.12. Typed (`py.typed`), `@dataclass(frozen=True, slots=True)` results, `enum.StrEnum` for closed sets, `pathlib.Path` for paths.
- Wheels carry the WASM modules (hash-pinned); `pip install opencdr` / `uv add opencdr` needs no compiler and no network at runtime.
- Run with `uv run --project hosts/python pytest`; lint with `uvx --offline ruff check hosts/python` and `ruff format --check`.

## 3. Node host (`hosts/node`)

- Zero runtime dependencies if the accepted design allows it: the built-in `WebAssembly` API in an LTS Node (>= 22), ESM, JSDoc or TypeScript types shipped. Tests run with the built-in runner (`node --test`).
- V8 has no instruction metering: the CPU budget is whatever the accepted ABI decision says (worker thread + deadline + terminate, or metered modules). Never ship without one.
- npm package carries the WASM modules (hash-pinned); `npm i opencdr` needs no build step.

## 4. Repo tools, scripts and corpus generators (`tools/`, `scripts/`, `corpus/**/gen.py`)

- Always run via `uv`: **never** bare `python`, `python3` or `pip`. Standalone scripts use PEP 723 inline metadata and `uv run --no-project <script>`; stdlib only wherever possible so they run offline in milliseconds. Third-party test oracles (e.g. Pillow) go in the script's own `dependencies`.
- Corpus generators are deterministic, take no network and no unseeded randomness, write only to the path they are given, and never execute what they generate.
- Never invoke a system tool (viewer, converter, `gs`, `ffmpeg`, a browser) on a corpus file outside the harness.

## 5. Design & code quality

1. **Explicit composition & zero hidden globals.** Pass configuration, paths, runners and streams explicitly so tests use real components with real small files, not patches of our own code.
2. **DX-quality errors:** every message names **what** failed (stable code), **why** (limit/rule and its value) and **the exact flag/key that fixes it**; never input bytes or metadata values.
3. **Lint bar:** `uvx --offline ruff check <paths>` and `ruff format --check <paths>` (or `make py-lint`); never weaken a lint config to get green.
