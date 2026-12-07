# OpenCDR root Makefile: unified quality gates for Rust crates, the Python/Node hosts, the CVE corpus and docs.
#
#   make help          # list targets
#   make fast-check    # per-task gate: guard + Rust fmt/clippy/rustdoc/tests + Python lint + tool and host tests
#   make check         # epic/release gate: check-core (fast-check + deny + notices + cve-check + budgets --check + e2e-hosts + fuzz smoke + docs + tables) + proofs (the Lean gate, ADR-0004)
#   make proofs        # the Lean gate alone: toolchain pin, statement pin, lake build, Gate replay, kernel replay, tables, spec mutants, verifier (scripts/proofs.sh)
#   make wiring        # fail while any gate below is still a stub (a milestone cannot ship with one)
#
# Gates that need real code (wasm, cve, budgets, e2e-hosts, fuzz) are implemented by `scripts/<name>.sh`.
# A missing script prints `NOT WIRED` instead of silently passing; the epic that builds the thing adds
# the script, and `make wiring` goes green. Every wired gate must fail when it ran zero tests.

UV ?= uv
UVX ?= uvx --offline
# The interpreter of the exhaustive Unicode cross-check (tools/tests/tables_exhaustive.py, its `unicodedata` floor
# UNICODE_17_ASSIGNED): CPython 3.15 ships Unicode 17.0.0. The runner's default Python (3.12) has 15.0.0 and fails the
# floor. uv downloads 3.15 where it is missing. Change it only together with the floor.
UNICODEDATA_PYTHON := 3.15
CARGO ?= cargo

CRATES := $(wildcard crates/*/Cargo.toml)
# The embedded modules of the `opencdr` crate (scripts/modules-build.sh). Defined here, before the Rust targets that
# depend on them: make expands a rule's prerequisites when it reads the rule.
MODULES_STAMP := dist/modules/.inputs.sha256
MODULES_BUILT := dist/modules/.built
PY_HOST := $(wildcard hosts/python/pyproject.toml)
NODE_HOST := $(wildcard hosts/node/package.json)
PY_PATHS := tools scripts corpus $(if $(PY_HOST),hosts/python)
GATES := wasm cve budgets e2e-hosts fuzz proofs
# The one list of shipped target triples (tools/notices.toml). Recursive: only the targets that use it evaluate it.
SHIPPED_TRIPLES = $(shell $(UV) run --no-project tools/notices.py triples)

# rs(<command>): run a cargo command only when the workspace has crates.
define rs
@if [ -z "$(CRATES)" ]; then echo "[no crates yet] $@: nothing to do"; else $(1); fi
endef

# gate(<name>[,<args>]): run scripts/<name>.sh, or say loudly that it does not exist yet.
define gate
@if [ -f scripts/$(1).sh ]; then bash scripts/$(1).sh $(2); else echo "NOT WIRED: $(1) (scripts/$(1).sh does not exist yet)" >&2; fi
endef

.PHONY: help setup fast-check check check-core clean guard inputs-check forbid-gate wiring wiring-report \
        rs-format rs-fmt rs-lint rs-doc rs-test rs-test-light guests modules deny notices coverage mutants mutants-verifier \
        py-format py-lint host-test node-addon fixtures cve-test tools-test \
        wasm cve cve-check cve-links budgets budgets-check e2e-hosts fuzz verifier c-guest proofs \
        docs-check docs-serve tables-check tables-exhaustive proofs-measure

help: ## Show available Make targets
	@grep -E '^[a-zA-Z0-9_-]+:.*?## .*$$' $(MAKEFILE_LIST) | sort | awk 'BEGIN {FS = ":.*?## "}; {printf "\033[36m%-16s\033[0m %s\n", $$1, $$2}'

setup: ## One-time toolchain setup: the WASM target the guests build for
	rustup target add wasm32-unknown-unknown

fast-check: guard forbid-gate rs-fmt rs-lint rs-doc rs-test py-lint cve-test tools-test host-test wiring-report ## Per-task gate (seconds to minutes)

check-core: fast-check deny notices cve-check budgets-check e2e-hosts fuzz c-guest docs-check tables-exhaustive ## Every epic gate except the Lean proofs (CI's `check` job runs this)

check: check-core proofs ## Epic/release gate (run once per epic): check-core, then the Lean proofs

clean: rs-format py-format ## Format Rust and Python

guard: ## Refuse .env secrets, committed WASM and archives, files over 5 MiB, plain files over 64 KiB under corpus/ and tests/inputs/, Git LFS inputs over 8 MiB each or 1 GiB total
	$(UV) run --no-project tools/guard.py

inputs-check: ## Refuse Git LFS pointer files in tests/inputs and corpus (fails on a tree with no LFS inputs: exit 4)
	$(UV) run --no-project tools/lfs_check.py tests/inputs corpus

forbid-gate: ## TIFF writer forbid gate: every crate of its wasm32 tree forbids unsafe code; no build script or proc-macro; miniz_oxide and adler2 as pinned (tools/forbid_gate.py)
	$(UV) run --no-project tools/forbid_gate.py

rs-format: ## Format the Rust workspace
	$(call rs,$(CARGO) fmt --all)

rs-fmt: ## Check Rust formatting
	$(call rs,$(CARGO) fmt --all -- --check)

rs-lint: $(if $(CRATES),$(MODULES_BUILT)) ## Clippy with warnings denied
	$(call rs,$(CARGO) clippy --workspace --all-targets --locked -- -D warnings)

rs-doc: $(if $(CRATES),$(MODULES_BUILT)) ## rustdoc with warnings denied
	$(call rs,RUSTDOCFLAGS="-D warnings" $(CARGO) doc --workspace --no-deps --locked)

# The verifier module the host tests load. It is rebuilt only when the content of its inputs changed: the verifier's
# import closure (the OpenCDR modules `OpenCDRWasm` imports, transitively, read from their import headers), runtime/,
# the lakefile, the toolchain pin and the build and check scripts (see the stamp below). Proof-only modules (Sim,
# Audit, the cases) are not inputs, so a proof edit leaves the stamp unchanged. A fresh checkout builds the module
# once and a current tree skips it. `make verifier` forces the full two-build run. Markdown is not an input.
VERIFIER_WASM := dist/verifier/verifier.wasm
VERIFIER_STAMP := dist/verifier/.inputs.sha256

# Staleness is decided by content, never by timestamps (a restored cache or a fresh checkout has arbitrary
# mtimes). The stamp holds the SHA-256 of the verifier's inputs (scripts/verifier-build.sh --inputs-sha256).
# The FORCE rule recomputes it on every run and rewrites the file only when the hash changed, so the stamp's
# mtime moves only with the content; the module depends on the stamp alone. `+` runs the rule under `make -n`
# too, so a dry run sees the same staleness as a real run.
FORCE:

$(VERIFIER_STAMP): FORCE
	+@mkdir -p $(dir $@) && bash scripts/verifier-build.sh --inputs-sha256 > $@.new && { if cmp -s $@.new $@; then rm -f $@.new; else mv $@.new $@; fi; }

$(VERIFIER_WASM): $(VERIFIER_STAMP)
	bash scripts/verifier-build.sh

# The guest test modules (dist/guests: the PNG encoder and decoder, identify, the hostile decoder). They are built
# once per run, never by a test: scripts/wasm.sh owns every build flag (its one table), and the stamp hashes every
# Rust source and manifest outside the host crate, Cargo.lock and the script (scripts/wasm.sh --inputs-sha256), so a
# change to any input rebuilds them and an unchanged tree skips the build. `make guests` forces the build; `make wasm`
# forces it too and also checks identify.wasm.
GUESTS_STAMP := dist/guests/.inputs.sha256
GUESTS_BUILT := dist/guests/.built

$(GUESTS_STAMP): FORCE
	+@mkdir -p $(dir $@) && bash scripts/wasm.sh --inputs-sha256 > $@.new && { if cmp -s $@.new $@; then rm -f $@.new; else mv $@.new $@; fi; }

$(GUESTS_BUILT): $(GUESTS_STAMP)
	bash scripts/wasm.sh && touch $@

guests: $(GUESTS_STAMP) ## Build the guest test modules into dist/guests (every module, when the inputs changed; `make rs-test` does this too)
	bash scripts/wasm.sh && touch $(GUESTS_BUILT)

# The C recipe's probe (scripts/c-guest.sh; docs/design/c-guest-build.md): a zero-import C decoder built twice with the pinned
# wasi-sdk and compared. `make rs-test` builds it when its inputs changed (the host test loads it); `make c-guest` forces it.
C_GUEST_WASM := dist/c-guest/probe.wasm
C_GUEST_STAMP := dist/c-guest/.inputs.sha256

$(C_GUEST_STAMP): FORCE
	+@mkdir -p $(dir $@) && bash scripts/c-guest.sh --inputs-sha256 > $@.new && { if cmp -s $@.new $@; then rm -f $@.new; else mv $@.new $@; fi; }

$(C_GUEST_WASM): $(C_GUEST_STAMP)
	bash scripts/c-guest.sh

c-guest: $(C_GUEST_STAMP) ## Build the C recipe's probe module twice, compare and check it -> dist/c-guest (forced; `make rs-test` builds it when stale)
	bash scripts/c-guest.sh

# The modules the `opencdr` crate embeds (dist/modules: identify, verifier, png-decode, png-encode, and pins.rs). The
# crate's `include_bytes!` needs them, so every Rust target that compiles it depends on MODULES_BUILT. The stamp hashes
# the four embedded modules and the script (scripts/modules-build.sh --inputs-sha256), so the copy runs only when a
# module's content changed. It depends on the verifier and the guests, which the stamp hashes, so they build first.
$(MODULES_STAMP): FORCE $(VERIFIER_WASM) $(GUESTS_BUILT)
	+@mkdir -p $(dir $@) && bash scripts/modules-build.sh --inputs-sha256 > $@.new && { if cmp -s $@.new $@; then rm -f $@.new; else mv $@.new $@; fi; }

$(MODULES_BUILT): $(MODULES_STAMP) $(VERIFIER_WASM) $(GUESTS_BUILT)
	bash scripts/modules-build.sh && touch $@

modules: $(MODULES_BUILT) ## Embed the modules the opencdr crate links into dist/modules (every Rust gate does this first)

rs-test: $(if $(CRATES),$(VERIFIER_WASM) $(GUESTS_BUILT) $(C_GUEST_WASM) $(MODULES_BUILT)) ## Run every Rust test (building the verifier, the guest modules, the C probe and the embedded modules first when missing or stale), and fail if any test is #[ignore]d
	$(call rs,$(CARGO) test --workspace --locked)
	$(call rs,! $(CARGO) test --workspace --locked -- --list --ignored 2>/dev/null | grep -q ': test')

rs-test-light: $(if $(CRATES),$(GUESTS_BUILT)) ## Quick local loop: every crate's tests except opencdr-host and opencdr (the guest modules, not the verifier); not part of fast-check
	$(call rs,$(CARGO) test --workspace --exclude opencdr-host --exclude opencdr --exclude opencdr-cli --locked)
	@echo "rs-test-light: opencdr-host, opencdr and opencdr-cli were NOT run (they load $(VERIFIER_WASM) or the embedded modules); make rs-test runs the full suite"

# The deny body. Make expands it only in the has-crates branch below, so `$(SHIPPED_TRIPLES)` (a `uv` call) never runs without crates.
DENY_RUN = if ! command -v cargo-deny >/dev/null; then echo "cargo-deny is not installed: cargo install cargo-deny --locked" >&2; exit 1; fi; t_list='$(SHIPPED_TRIPLES)'; if [ -z "$$t_list" ]; then echo "no shipped triples: 'tools/notices.py triples' printed none (is uv installed?)" >&2; exit 1; fi; $(CARGO) deny check || exit 1; for t in $$t_list; do $(CARGO) deny --target "$$t" check || exit 1; done

deny: ## cargo-deny: licences (no GPL/LGPL/AGPL), advisories, sources; then every shipped target triple
	@$(if $(CRATES),$(DENY_RUN),echo "[no crates yet] $@: nothing to do")

notices: ## THIRD-PARTY-NOTICES.md for every shipped package into target/notices (policy: deny.toml; data: tools/notices.toml)
	@if [ -z "$(CRATES)" ]; then echo "[no crates yet] $@: nothing to do"; \
	else $(UV) run --no-project tools/notices.py generate; fi

coverage: ## Coverage of story tests: make coverage TESTS="-p opencdr-ir --tests" FILES="crates/opencdr-ir/src/verify.rs"
	@command -v cargo-llvm-cov >/dev/null || { echo "cargo-llvm-cov is not installed: cargo install cargo-llvm-cov --locked" >&2; exit 1; }
	$(CARGO) llvm-cov $(TESTS) --show-missing-lines $(if $(FILES),| grep -F $(addprefix -e ,$(FILES)))

mutants: ## Mutation testing on disk scratch: make mutants CRATE=opencdr-ir
	@test -n "$(CRATE)" || { echo "usage: make mutants CRATE=<crate>" >&2; exit 2; }
	mkdir -p $(HOME)/.cache/opencdr-mutants
	TMPDIR=$(HOME)/.cache/opencdr-mutants $(CARGO) mutants -p $(CRATE)

# The mutation gate of the Rust reference verifier (docs/design/ir-reference-verifier.md). It runs for minutes, so it is
# not part of fast-check or check. The previous outcomes are removed first, so the gate reads this run only, and the
# locked dependency graph is used. cargo-mutants' exit status is passed on: scripts/mutants-gate.sh judges the outcomes
# file itself (killed = (caught + timeout) / (caught + timeout + missed) must reach 85 %).
mutants-verifier: ## Mutation gate of the Rust reference verifier: cargo-mutants on opencdr-ir's src/reference, at least 85 % killed (long; not in fast-check or check)
	mkdir -p $(HOME)/.cache/opencdr-mutants
	rm -rf mutants.out
	TMPDIR=$(HOME)/.cache/opencdr-mutants $(CARGO) mutants -p opencdr-ir --file 'crates/opencdr-ir/src/reference/**' --cargo-arg=--locked; bash scripts/mutants-gate.sh $$?

py-format: ## Format Python tools, scripts, corpus generators and the Python host
	$(UVX) ruff format $(PY_PATHS)

py-lint: ## Ruff check + format check
	$(UVX) ruff check $(PY_PATHS)
	$(UVX) ruff format --check $(PY_PATHS)

fixtures: ## Write the fixture files the host tests read into dist/fixtures (scripts/e2e/inputs.py; standard library only)
	$(UV) run --no-project scripts/e2e/inputs.py dist/fixtures

node-addon: $(if $(NODE_HOST),$(MODULES_BUILT)) ## Build the Node addon (debug, as the host tests use it) into hosts/node/opencdr.node
	$(if $(NODE_HOST),bash scripts/node-addon.sh dev,@echo "[no node host yet] $@")

# The host tests build the debug profile: the Python extension through uv's editable install (maturin, MATURIN_PEP517_ARGS
# selects the profile) and the Node addon through scripts/node-addon.sh. The release builds are `make e2e-hosts` and `make check`.
host-test: $(if $(CRATES),$(MODULES_BUILT)) $(if $(NODE_HOST),node-addon) $(if $(PY_HOST),fixtures) ## Python and Node host suites (debug profile)
	$(if $(PY_HOST),MATURIN_PEP517_ARGS="--profile dev" $(UV) run --project hosts/python --reinstall-package opencdr pytest hosts/python/tests,@echo "[no python host yet] $@")
	$(if $(NODE_HOST),cd hosts/node && node --test test/*.test.js,@echo "[no node host yet] $@")

wasm: $(GUESTS_STAMP) ## Build every guest WASM module into dist/guests, then check identify.wasm (scripts/wasm.sh; forced)
	$(call gate,wasm)
	@if [ -f scripts/wasm.sh ]; then touch $(GUESTS_BUILT); fi

# cve runs inputs-check first: a corpus run over zero entries or over pointer files must never pass.
cve: inputs-check ## Validate the CVE corpus, print the ledger, regenerate docs/testing/CVE-COVERAGE.md (ARGS=--release|--check)
	$(call gate,cve,$(ARGS))

cve-check: inputs-check ## Verify, never rewrite: fail if docs/testing/CVE-COVERAGE.md is stale (used by make check)
	$(call gate,cve,--check)

cve-links: ## Check every CVE Source URL over the network (the only network step; writes nothing)
	$(call gate,cve,--links)

cve-test: ## Unit-test the CVE ledger generator (stdlib unittest)
	uv run --no-project python -m unittest discover -s scripts/tests -t scripts -p 'test_*.py'

tools-test: ## Unit-test the tools/ scripts (notices generator: real cargo, real path crates; stdlib unittest)
	$(UV) run --no-project python -m unittest discover -s tools/tests -t tools -p 'test_*.py'

# The exhaustive Unicode cross-checks run in check-core. The regeneration check (`gen_ucd_tables.py --check`) runs once per
# `make check`, in the proofs gate's tables step (scripts/proofs.sh); `make tables-check` runs both, for a developer.
tables-exhaustive: ## The exhaustive Unicode cross-checks against the reference normaliser (ADR-0004; needs the UCD cache or network)
	$(UV) run --no-project --python $(UNICODEDATA_PYTHON) python -m unittest discover -s tools/tests -t tools -p 'tables_exhaustive.py'

tables-check: tables-exhaustive ## Unicode tables: regenerate from the pinned UCD 18.0.0 and diff, then the exhaustive cross-checks (ADR-0004; needs the UCD cache or network)
	$(UV) run --no-project tools/gen_ucd_tables.py --check

budgets: ## Measure the PNG ladder, fit the resource constants and write png_measured.rs (scripts/budgets.sh; about 7 minutes)
	$(call gate,budgets)

budgets-check: ## Measure the PNG ladder and verify the committed constants row by row against the contract (scripts/budgets.sh --check)
	$(call gate,budgets,--check)

e2e-hosts: $(if $(CRATES),$(MODULES_BUILT)) ## The CLI, Rust, Python and Node give byte-identical output and identical rejections (scripts/e2e-hosts.sh)
	$(call gate,e2e-hosts)

fuzz: ## Smoke-run every fuzz target (scripts/fuzz.sh)
	$(call gate,fuzz)

verifier: $(VERIFIER_STAMP) ## Verifier wasm, forced: two clean builds, smoke test (incl. the F3 fuel families), shape check -> dist/verifier/verifier.wasm (`make rs-test` builds it only when stale)
	bash scripts/verifier-build.sh

# The Lean gate (ADR-0004 decision 6). It runs scripts/proofs.sh directly, so a missing script fails here (the soft
# `gate` helper would print NOT WIRED and pass). The verifier module is not a prerequisite: the gate's last step builds
# it when stale, after the cheap steps have run.
proofs: ## The Lean gate: toolchain and statement pins, lake build --wfail, checker, Gate replay, kernel replay, tables, spec mutants, verifier (scripts/proofs.sh)
	bash scripts/proofs.sh

proofs-measure: $(VERIFIER_WASM) ## The measured keys of the fallback conditions F1-F6 (ir-proofs.md section 6), one key=value line each (scripts/proofs-measure.py; the nightly job's summary)
	$(UV) run --no-project scripts/proofs-measure.py

wiring-report: # Non-failing status of the stub gates (part of fast-check)
	@for g in $(GATES); do if [ -f scripts/$$g.sh ]; then s=wired; else s="NOT WIRED"; fi; printf '  gate %-10s %s\n' $$g "$$s"; done

wiring: ## Fail while any gate is still a stub
	@missing=0; for g in $(GATES); do if [ ! -f scripts/$$g.sh ]; then echo "NOT WIRED: $$g" >&2; missing=1; fi; done; exit $$missing

docs-check: ## Build the documentation site with --strict (zero broken links/anchors)
	$(UVX) zensical build --strict

docs-serve: docs-check ## Serve the built site on http://127.0.0.1:8080
	$(UV) run --no-project python -m http.server --directory site --bind 127.0.0.1 8080
