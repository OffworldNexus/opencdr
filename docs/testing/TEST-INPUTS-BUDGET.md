# Test inputs: Git LFS budget and job pull plan

Scope: how much of the GitHub Git LFS allowance the test inputs under `tests/inputs/` and `corpus/` may use, and what each CI job pulls. Input sizes come from `docs/research/test-inputs.md`, section 5. The CI decision belongs to the owner, on #55.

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
| Per LFS file | 8 MiB (8.4 MB) | valid inputs are each at most 5 MiB (#57), leaving headroom; the malicious set is assumed to be 20 MB in total until #58 closes | `tools/guard.py` `LFS_MAX_FILE_BYTES`, enforced by `make guard` |
| Plain file under `corpus/` or `tests/inputs/` | 64 KiB (65.5 KB) | text stays in plain git and must stay small, so history stays light | `tools/guard.py` `CORPUS_MAX_FILE_BYTES`; enforced today |

The 128 MiB sizing existed only for camera RAW, which is out of M1 (#66), so it is dropped.

**What the guard does and does not see.** `make guard` reads the declared `size` of every LFS pointer in the index under `corpus/` and `tests/inputs/`, and checks each one against the 8 MiB per-file cap and the 1 GiB total. It trusts the declared size: a pointer that lies about its size is not caught by the guard. The backstops are the upload itself, which stores the real bytes, and CI's `lfs: true` checkout. The guard runs only through `make guard`; a `--no-verify` push or a clone with `GIT_LFS_SKIP_SMUDGE=1` is covered only by CI. LFS paths outside `corpus/` and `tests/inputs/` are not counted in the total.

**The 1 GiB cap protects storage, not bandwidth.** One full pull at the cap is about 1,074 MB, so about 10 such pulls use the whole 10 GiB bandwidth quota. Bandwidth is protected by the pull plan (B with cache) and the re-plan trigger below. The cap value is the owner's decision on #55. The alternative is 256 MiB (268 MB): the planned pull is 31.8 MB, so 256 MiB still leaves about 8x headroom.

## The wild set

`tests/inputs/wild/` holds 286 real-world files, all accepted: 161 PngSuite, 104 libpng, 10 ICC profiles, 7 WebP, 2 Commons JPEG, and 2 PNG (image-png and Commons). Their sizes are measured, 4,979,775 bytes in total (research note, "Result of the commit phase"). They are Git LFS-tracked and count against the same account quota and the same guard caps as the generated set. Nothing under `tests/inputs/wild/` enters a published wheel, npm package or crate. Its `NOTICE.md` and licence texts are plain text.

## Pull plan per job

`.github/workflows/ci.yml` has two jobs, and both check out with `lfs: true`, so each run downloads every LFS object. `fast-check` runs `make fast-check`, which does not run the CVE gate; `check` runs `make check`.

Input sizes, measured: generated set 2.23 MB (138 files) plus wild set 4.98 MB (286 files) = 7.21 MB, 424 files. The planning figure was 11.8 MB (6.7 MB generated worst case plus 5.1 MB wild); the measured total is lower, so the 32 MB pull plan below is a conservative ceiling. Malicious set (#58, not built yet): 20 MB, an assumption until #58 closes. Full pull = 7.2 + 20 = 27.2 MB, which the planned 32 MB still covers. The 20 MB malicious figure is the input most likely to move. The projection tables keep the 32 MB figure.

- **A: both jobs pull everything.** 32 MB per job per run. No cache and no workflow logic.
- **B (recommended): `fast-check` checks out with `lfs: false`; `check` restores `.git/lfs` from an Actions cache, then runs `git lfs pull`.** Cache key: `hashFiles('tests/inputs/valid/*/provenance.toml', 'tests/inputs/wild/*/provenance.toml', 'corpus/**/cve.toml')`, once the manifests exist (one `provenance.toml` per format directory). fast-check pulls 0 MB. check pulls 32 MB on a cache miss and 0 MB on a hit, because `git lfs pull` reads the local objects.

```mermaid
flowchart LR
  P["push or PR"] --> F["fast-check: lfs false"]
  P --> C["check: restore .git/lfs"]
  F --> F0["0 MB"]
  C --> H{"cache hit?"}
  H -- yes --> C0["0 MB"]
  H -- no --> C1["git lfs pull: 32 MB"]
  C1 --> S["save cache"]
```

Two conditions for B. `make fast-check` must not run `tools/lfs_check.py` over the inputs, because it refuses pointer files. If a host critical suite needs the inputs in fast-check, that job uses the same cache key: a miss costs 11.8 MB and a hit costs 0 MB. The fourth row of the projection counts 20 misses (20 × 11.8 MB = 236 MB); without the cache it would be 110 × 11.8 MB = 1,298 MB (1.21 GiB, 12.1 %). The Actions cache has its own limits and is separate from the LFS quota.

Recommendation: B. Decision: owner, on #55.

## Monthly projection

Assumed: 80 pull-request pushes plus 30 develop or release runs, which is 110 runs a month, each running both jobs. For B, 20 cache misses per job per month (a manifest change or a branch's first run).

| Scenario | Arithmetic | Bandwidth | Of 10 GiB |
|---|---|---|---|
| A | 110 × 2 × 32 MB = 7,040 MB | 6.56 GiB | 66 %, 0.44 GiB under the 7 GiB trigger |
| B without cache | 110 × 32 MB = 3,520 MB | 3.28 GiB | 33 % |
| B with cache (recommended) | 20 × 32 MB = 640 MB | 0.60 GiB | 6.0 % |
| B with cache, fast-check needs the inputs | 20 × 32 MB + 20 × 11.8 MB = 876 MB | 0.82 GiB | 8.2 % |

Storage, where every committed version counts in full:

| Case | Arithmetic | Stored | Of 10 GiB |
|---|---|---|---|
| Planned set (includes the 20 MB assumption for #58) | 31.8 MB | 0.03 GiB | 0.3 % |
| Each file re-committed up to 3 times this month | 4 versions × 31.8 MB = 127.2 MB | 0.12 GiB | 1.2 % |
| Worst case, every file at the 1 GiB cap | 4 versions × 1 GiB | 4 GiB | 40 % |

Deleting LFS objects mid-month does not lower that month's storage. The only levers are fewer and smaller commits.

## Re-plan trigger

Re-plan when LFS bandwidth in the billing cycle passes 7 GiB (70 %), or stored LFS passes 5 GiB (50 %). The lead of the next epic reads the GitHub Billing page at the start of the epic and records both numbers on the epic issue. If a trigger fires, the lead re-plans before the next push: B with cache, fewer re-commits, or a budget decision for the owner. GitHub also sends emails at 90 % and 100 % of included usage; those are backstops, not the trigger.

## Refresh when

#57 is committed: the wild set's sizes are measured (286 files, one `provenance.toml` per format directory), and the estimates above are replaced by those measurements. #58 close replaces the 20 MB assumption with the measured malicious set. Then recompute the 32 MB pull, the cap headroom and the tables.

## See also

- `CONTRIBUTING.md`, "Test inputs and Git LFS"
- `docs/research/test-inputs.md`, sections 2b and 5
- `.github/workflows/ci.yml`
