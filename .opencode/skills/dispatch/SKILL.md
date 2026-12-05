---
name: Dispatch
description: How OpenCDR orchestrators spawn subagents. Covers the routing table, crisp standalone briefs naming the issue, the 1-Cargo-writer rule, fast-check vs check gate split, and the escalation ladder.
---

# Dispatch protocol

## Routing table

| Agent | Tier | Responsibility | Can spawn |
|---|---|---|---|
| `conductor` | mid (Sonnet) | Top-level loop over GitHub milestones and epics; starts one `lead` per epic; opens release PRs; talks to the owner. Never edits code/docs. | `lead`, `planner`, `strategist`, `architect`, `expert`, `researcher`, `cve-lab`, `review-arch`, `review-sec`, `review-dx`, `writer`, `implementer`, `curator` |
| `lead` | mid (Sonnet) | Owns one epic (`EPIC=#<n>`): its worktree, branch and PR. Runs 1 sequential Cargo writer, parallel `review-arch` + `review-sec` + `review-dx`, noise filtering, one commit per task, `make check` once at the epic gate. | `implementer`, `writer`, `cve-lab`, `review-arch`, `review-sec`, `review-dx`, `planner`, `researcher`, `visual-checker`, `expert`, `architect`, `strategist` |
| `planner` | cheap (Haiku) | Turns a milestone or epic into **3–4 coarse vertical slices** as sub-issues; triages `status:triage` issues. | `explore` |
| `implementer` | cheap (Haiku) | Implements guest/host Rust, Python and Node host code and lab-first tests (`make fast-check`). Never commits. | `explore` |
| `writer` | cheap (Haiku) | Lean (`75–95` lines), visual, command-first user docs, DX specs and resource-page prose (`make docs-check`). Never touches `crates/` or `hosts/`. | — |
| `cve-lab` | mid (Sonnet) | Curates the major-CVE list per media class; writes inert reproducers and manifests under `corpus/`; reports coverage and failures. Never touches code. | `researcher`, `explore` |
| `review-arch` | cheap (Haiku) | Architecture, Constructor IoC, deduplication, crate boundaries, test quality of `git diff <base>`. Read-only. | — |
| `review-sec` | mid (Sonnet) | Attacks the wall: verifier, IR, budgets, capabilities, metadata, corpus coverage. Read-only. Its `[BLOCKER]`/`[MAJOR]` are never filtered as noise. | — |
| `review-dx` | cheap (Haiku) | CLI craft, library ergonomics across three hosts, error messages, visual docs. Read-only. | — |
| `researcher` | cheap (Haiku) | Formats, codecs, runtimes, licenses, CVE mechanics -> `docs/research/`. | `researcher`, `explore` |
| `visual-checker` | cheap (Haiku) | Opens the built Zensical site in a browser; Mermaid, tabs, light/dark/mobile screenshots. Read-only. | — |
| `architect` | **expensive** (Opus) | IR contract, guest/host ABI, Policy and DX surfaces, per-format pipelines and resource models. | `review-arch`, `review-sec`, `review-dx`, `researcher`, `explore` |
| `strategist` | **expensive** (Opus) | Owns milestone exit criteria and `docs/VISION.md`; milestone gates (CVE and resource audits), design acceptance, replans. | `planner`, `researcher`, `review-arch`, `review-sec`, `review-dx`, `writer`, `implementer`, `visual-checker`, `explore` |
| `expert` | **expensive** (Opus) | Last resort when cheap attempts fail on a hard bug or cross-cutting surgery. | `explore`, `researcher` |
| `curator` | **expensive** (Opus) | Dead code, factorisation, tech-debt hunt; one PR per pass. | `implementer`, `researcher`, `review-arch`, `review-sec`, `review-dx`, `explore` |

## Brief template (parent -> child)

Children start with **zero context**; do not ask leaf agents to load skills. Keep briefs <= 35
lines, paste the issue's Goal/Paths/Acceptance (workers do not call `gh`), and name exact files:

```text
ROLE: You are `<agent>` for OpenCDR issue #<n> "<title>".
WORKTREE: <absolute path of the epic worktree>; work only there.
GOAL / ACCEPTANCE: <pasted from the issue>
TARGETS: <exact file paths to read/edit>; also read docs/knowledge/LESSONS.md.
ATTEMPT: <n>. <If a fix pass: list ONLY the filtered genuine [BLOCKER]/[MAJOR] defects.>
SCOPE: Only touch <paths from the issue>.
VERIFY: run <make fast-check | make docs-check | acceptance cmd> ONCE at the end.
DO NOT: git add/commit/push, gh, read .env, open or convert a corpus file with any host tool, or edit files after the final check.
REPORT: reply with the report block below.
```

## Report template (child -> parent)

```text
STATUS: done | needs_split | blocked | failed
ISSUE: #<n>
SUMMARY: <2-4 lines>
EVIDENCE: <one line per verification command: PASS/FAIL + command + tail>
FILES: <changed paths, comma-separated>
FOLLOWUPS: <out-of-scope findings, one line each, or "none">
RELEASE_READY: <optional: version, when a milestone gate passed>
BLOCKER: <only if blocked/failed: exact cause and what unblocks it>
SPLIT: <only if needs_split: 3-4 coarse vertical slices, one line each>
```

The parent turns `SUMMARY` + `EVIDENCE` into the issue comment and each `FOLLOWUPS` line into a new
`status:triage` issue.

## Concurrency & gates

- **1 sequential Cargo writer per worktree:** at most one `implementer`/`expert` at a time, so
  `Cargo.lock` and `target/` never collide. Different epics run in different worktrees, so two leads
  may run in parallel, but never two fuzz-heavy or benchmark-heavy gates at once (`make fuzz`,
  `make budgets`, `cargo mutants`): they measure memory and time and must not share the machine.
- **Parallel read-only reviews:** `review-arch`, `review-sec` and `review-dx` together, against `<base sha>`.
- **Gate split:** tasks run `make fast-check` (or `make docs-check`); `make check` runs once per epic.

## Escalation ladder

| Trigger | Action |
|---|---|
| Review finds a genuine `[BLOCKER]`/`[MAJOR]` | Filter noise (paperwork nits, guard-script requests, `MINOR` style churn) — **never a `review-sec` finding**; dispatch **one** consolidated fix pass to the cheap owner. |
| The fix pass fails, or the same genuine bug repeats | Comment `Escalated to expert: <reason>.` on the task, dispatch `expert`. |
| `expert` fails | Label the task `status:blocked`, comment the cause, report up; `conductor` asks `strategist` to replan the epic. |
| `needs_split` | Keep the task; `planner` adds 3–4 sub-issues under it, and the lead works those instead. |
| IR, ABI or Policy surface change (`owner:architect`) | `architect`, then `strategist` acceptance. |
| A corpus entry fails (payload passes through) | `kind:bug`, top priority; the entry is never loosened to pass. |
| Milestone gate | `strategist`, always. |
