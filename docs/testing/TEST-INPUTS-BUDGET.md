# Test inputs: Git LFS budget and job pull plan

Scope: how much of the GitHub Git LFS allowance the test inputs under `tests/inputs/` and `corpus/` may use, and what each CI job pulls. Input sizes come from `docs/research/test-inputs.md` ("Result of the commit phase"); its section 5 holds the method. Malicious-set sizes come from #58. The CI decision belongs to the owner, on #55.

## Quota

| Item | Included (GitHub Free) | How usage is counted | Source, read 2026-12-05 |
|---|---|---|---|
| Bandwidth | 10 GiB per billing cycle | every LFS download, including each CI checkout | GitHub Docs, "About billing for Git Large File Storage" |
| Storage | 10 GiB | all LFS objects of the repository, each committed version in full, accrued hourly and reset each billing cycle | same page |

Units: sizes are in MB (10^6 bytes); quotas are in GiB (2^30 bytes), so 1 GiB = 1,073.7 MB and 10 GiB = 10,737 MB. Guard caps are written in MiB and KiB, as `tools/guard.py` writes them.

Bandwidth and storage count against the repository owner's account, so other repositories on that account add to every number below. With a $0 budget, LFS is blocked for the rest of the calendar month once the bandwidth quota is used up, so pulls fail and CI goes red.

## Caps

| Cap | Value | Reason | Enforced by |
|---|---|---|---|
| Materialised LFS, total | 1 GiB (1,074 MB) | 10 % of the storage allowance; four versions at the cap are 4 GiB (40 %), still under the 5 GiB trigger, so re-commits fit | `tools/guard.py` `LFS_TOTAL_MAX_BYTES`, enforced by `make guard` |
| Per LFS file | 8 MiB (8.4 MB) | the largest measured file is 4.6 MB (a #58 entry), 55 % of the cap; accepted inputs are at most 2.1 MB | `tools/guard.py` `LFS_MAX_FILE_BYTES`, enforced by `make guard` |
| Plain file under `corpus/` or `tests/inputs/` | 64 KiB (65.5 KB) | text stays in plain git and must stay small, so history stays light | `tools/guard.py` `CORPUS_MAX_FILE_BYTES`; enforced today |

Today `make guard` counts 32.2 MiB (33.8 MB) of the 1,024 MiB total cap, 3.1 %.

The 128 MiB sizing existed only for camera RAW, which is out of M1 (#66), so it is dropped.

**What the guard does and does not see.** `make guard` reads the declared `size` of every LFS pointer in the index under `corpus/` and `tests/inputs/`, and checks each one against the 8 MiB per-file cap and the 1 GiB total. It trusts the declared size: a pointer that lies about its size is not caught by the guard. The backstops are the upload itself, which stores the real bytes, and CI's `lfs: true` checkout. The guard runs only through `make guard`; a `--no-verify` push or a clone with `GIT_LFS_SKIP_SMUDGE=1` is covered only by CI. LFS paths outside `corpus/` and `tests/inputs/` are not counted in the total.

**The 1 GiB cap protects storage, not bandwidth.** One full pull at the cap is about 1,074 MB, so about 10 such pulls use the whole 10 GiB bandwidth quota. Bandwidth is protected by the pull plan (B with cache) and the re-plan trigger below. The cap value is the owner's decision on #55. The alternative is 256 MiB (268 MB): the planning pull is 40 MB, so 256 MiB still leaves 6.7x headroom.

## The wild set

`tests/inputs/wild/` holds 286 real-world files, all accepted: 161 PngSuite, 104 libpng, 10 ICC profiles, 7 WebP, 2 Commons JPEG, and 2 PNG (image-png and Commons). Their sizes are measured, 4,979,775 bytes in total. They are Git LFS-tracked and count against the same account quota and the same guard caps as the generated set. Nothing under `tests/inputs/wild/` enters a published wheel, npm package or crate. Its `NOTICE.md` and licence texts are plain text.

## Pull plan per job

`.github/workflows/ci.yml` has two jobs, and both check out with `lfs: true`, so each run downloads every LFS object. `fast-check` runs `make fast-check`, which does not run the CVE gate; `check` runs `make check`.

Input sizes, measured: generated set 2,226,399 B (2.23 MB, 138 files) plus wild set 4,979,775 B (4.98 MB, 286 files) = 7,206,174 B (7.21 MB, 424 files). Malicious set (#58): 624 entries, 26,614,472 B (26.6 MB), largest 4,600,102 B. Full pull = 7.2 + 26.6 = 33.8 MB, the 32.2 MiB the guard counts. The planning ceiling is **40 MB per full pull**, 18 % above the measured 33.8 MB. The projection tables use 40 MB.

- **A: both jobs pull everything.** 40 MB per job per run. No cache and no workflow logic.
- **B (recommended): `fast-check` checks out with `lfs: false`; `check` restores `.git/lfs` from an Actions cache, then runs `git lfs pull`.** Cache key: `hashFiles('tests/inputs/valid/*/provenance.toml', 'tests/inputs/wild/*/provenance.toml', 'corpus/**/cve.toml')`, once the manifests exist (one `provenance.toml` per format directory). fast-check pulls 0 MB. check pulls 40 MB on a cache miss and 0 MB on a hit, because `git lfs pull` reads the local objects.

Fastest and slowest run: under B, fast-check downloads nothing and is the fastest; check is the slowest when it misses, at 40 MB. Under A, both jobs download 40 MB every run, so every run is bounded by that pull.

```mermaid
flowchart LR
  P["push or PR"] --> F["fast-check: lfs false"]
  P --> C["check: restore .git/lfs"]
  F --> F0["0 MB"]
  C --> H{"cache hit?"}
  H -- yes --> C0["0 MB"]
  H -- no --> C1["git lfs pull: 33.8 MB (ceiling 40 MB)"]
  C1 --> S["save cache"]
```

Two conditions for B. `make fast-check` must not run `tools/lfs_check.py` over the inputs, because it refuses pointer files. If a host critical suite needs the inputs in fast-check, that job uses the same cache key: a miss pulls only `tests/inputs/` (7.2 MB) and a hit costs 0 MB. The fourth row of the projection counts 20 misses in each job: 20 × 40 MB + 20 × 7.2 MB = 944 MB. Without the cache, the fast-check input pull alone would be 110 × 7.2 MB = 793 MB. The Actions cache has its own limits and is separate from the LFS quota.

Recommendation: B. Decision: owner, on #55.

## Monthly projection

Assumed: 80 pull-request pushes plus 30 develop or release runs, which is 110 runs a month, each running both jobs. For B, 20 cache misses per job per month (a manifest change or a branch's first run).

| Scenario | Arithmetic | Bandwidth | Of 10 GiB |
|---|---|---|---|
| A | 110 × 2 × 40 MB = 8,800 MB | 8.20 GiB | 82 %; 1.20 GiB over the 7 GiB trigger, which fires at about run 94 |
| B without cache | 110 × 40 MB = 4,400 MB | 4.10 GiB | 41 % |
| B with cache (recommended) | 20 × 40 MB = 800 MB | 0.75 GiB | 7.5 % |
| B with cache, fast-check needs the inputs | 20 × 40 MB + 20 × 7.2 MB = 944 MB | 0.88 GiB | 8.8 % |

Storage, where every committed version counts in full:

| Case | Arithmetic | Stored | Of 10 GiB |
|---|---|---|---|
| Measured set, one version | 7.2 + 26.6 = 33.8 MB | 0.03 GiB | 0.3 % |
| Planning ceiling, each file re-committed up to 3 times this month | 4 versions × 40 MB = 160 MB | 0.15 GiB | 1.5 % |
| Worst case, every file at the 1 GiB cap | 4 versions × 1 GiB | 4 GiB | 40 % |

Deleting LFS objects mid-month does not lower that month's storage. The only levers are fewer and smaller commits.

## Re-plan trigger

Re-plan when LFS bandwidth in the billing cycle passes 7 GiB (70 %), or stored LFS passes 5 GiB (50 %). The lead of the next epic reads the GitHub Billing page at the start of the epic and records both numbers on the epic issue. If a trigger fires, the lead re-plans before the next push: B with cache, fewer re-commits, or a budget decision for the owner. GitHub also sends emails at 90 % and 100 % of included usage; those are backstops, not the trigger.

At 40 MB per pull, plan A passes 7 GiB at about run 94 of 110, so A does not fit this budget. B with cache stays at 0.75 GiB.

## Refresh when

The input set changes: a file is added, removed or re-committed, a `provenance.toml` changes, or #58 adds or removes entries. Then re-measure the byte totals and recompute the 40 MB ceiling, the cap headroom and the tables. The sizes above are the measured sizes at the commit of #57 and #58.

## See also

- `CONTRIBUTING.md`, "Test inputs and Git LFS"
- `docs/research/test-inputs.md`, "Result of the commit phase" and section 5
- `.github/workflows/ci.yml`
