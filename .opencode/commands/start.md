---
description: Start or resume the autonomous OpenCDR DX-first loop (conductor + autopilot)
agent: conductor
---

Start (or resume) the OpenCDR autonomous loop now.

1. Load skills `dx-first`, `issue-tracker`, `dispatch` and `git-workflow`.
2. Follow your Boot procedure, then your Main loop, exactly as described in your agent instructions.
3. Remember the #1 rule: before coding any feature, its lean user-facing documentation (CLI plus Python, Node and Rust usage, and the resource page for the format) is written (`writer`, `<130` lines/page with Mermaid diagrams & admonitions) and reviewed (`review-dx` + `review-arch` + `review-sec`) first. And the #2 rule: the encoder only ever sees IR the verifier accepted.
4. Do not stop to report progress, and never ask the owner what to do next. Merge green PRs, keep up to two leads busy, and turn design questions into `kind:human` issues that block only their dependents. When everything left waits on the owner, end the turn quietly: autopilot wakes you again. Only the owner turns autopilot off (`/pause`).

Extra instructions from the owner (may be empty): $ARGUMENTS

Open work:

!`gh issue list --state open --limit 60 --json number,title,labels --jq '.[] | "#\(.number) \(.title) [\([.labels[].name] | join(","))]"'`
