## Goal
The rest: audio, video and other container formats, each disarmed the same way as images and PDFs (0.3.x).

## Context
- `docs/VISION.md` milestone M3. The scope of "the rest" is settled by `strategist` at the M2 gate: for each candidate container (archives, office formats, …) either a defined safe subset or an explicit, typed rejection.
- Reuses the IR family (video frames reuse the image IR), the verifier, the budgets and the corpus.
- Historic bug classes to cover (cve-lab curates and verifies): container chunk/atom overflows (Stagefright-class), codec state-confusion heap bugs, playlist/manifest SSRF and local-file reads, metadata-tag payloads, integer overflows in sample counts and durations, decompression-style bombs (huge durations, stream counts).

## Exit criteria
- Audio and video re-encoded from verified sample and frame IR; container metadata reduced to an allow-list; duration, size and stream-count limits enforced and documented in the resource models.
- Every in-scope class has its CVE corpus 100 % covered on every host, fuzz targets, and measured budgets.

## Acceptance
- [ ] Milestone gate by `strategist`: `RELEASE_READY: 0.3.0`.
