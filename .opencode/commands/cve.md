---
description: Sweep the CVE regression corpus for a media class (image, pdf, audio, video, container) - curate the major CVE list, fill the gaps, report failures
agent: conductor
---

Run a CVE-corpus sweep now. Media class and extra instructions from the owner (may be empty): $ARGUMENTS

1. Load skills `issue-tracker`, `dispatch` and `cve-corpus`.
2. Find or create the epic `CVE corpus: <class>` (`kind:epic`, `area:cve`, current milestone). If it has no sub-issues, spawn `planner` to slice it: (1) curate the class's major-CVE list (`owner:cve-lab`), (2) write the reproducers and manifests (`owner:cve-lab`), (3) close any harness gap `make cve` reveals (`owner:implementer`).
3. Spawn a `lead` with `EPIC=#<n>` and resume your Main loop. A corpus entry that fails (a payload that passes through) is a `kind:bug` above every other bug.
4. Reply with the coverage table from `docs/testing/CVE-COVERAGE.md` for the class once the lead reports.
