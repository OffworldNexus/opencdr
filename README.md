# OpenCDR

```console
$ uv tool install opencdr
$ opencdr disarm upload.bin -o clean.webp --kind image --max-dimensions 2048x2048
$ opencdr budget image 4000x3000        # the memory and fuel this image size needs
```

Lossy WebP, the output `-o clean.webp` names, is offered only once its encoder passes the `webp-lossy` trust gate; until then the command is refused with `output-not-available` (`key: output_format`), and the [policy](docs/policy.md) lists each output as it is offered.

Python, Node and Rust: the [quickstart](docs/quickstart.md) shows the same disarm call in each. The memory and fuel a size needs, and the defaults a policy gets, are generated from the model: see [Resources](docs/reference/resources.md).

> [!NOTE]
> **Status: pre-alpha, harness only.** The repository holds the specification and an autonomous agent setup that builds the project; no OpenCDR code exists yet. The commands above are the *design target*: names will be settled by the architect and the owner (see [`docs/VISION.md`](docs/VISION.md) §7).

**Memory-bounded content disarm and reconstruction for images, PDFs, audio and video, as WASM you drive from Python, Node or Rust.**

OpenCDR decodes a file in one sandboxed VM, streams a deliberately dumb intermediate representation (IR) through a strict verifier into a second VM, and writes a **brand-new file** from the verified IR and your policy. The encoder never reads the input file: it receives only frames the verifier accepted. It does not detect malicious documents: it gives you a safe way of decoding any document, inside limits you choose, with resource needs the documentation states.

## Why

Media parsers have a long history of memory-corruption and remote-code-execution bugs. Their formats are large, old and nested, and the same bug classes keep coming back: an arithmetic overflow in a size calculation, a header that declares more data than the file holds, a small file that inflates to gigabytes, a file that is also a script or an archive, metadata that carries terminal escapes or hidden characters, and an external reference fetched during parsing.

OpenCDR decodes and rebuilds from a verified intermediate representation. The decoder runs in a sandboxed VM with no capabilities, the verifier accepts only a closed, bounded grammar, and a second VM writes a fresh file from the accepted frames alone. An attack that works through the decoder must also pass the verifier, which makes exploitation substantially harder. Normalising odd or legacy formats into predictable output is a side benefit, not the purpose.

**What this does not cover:** bugs in the verifier, the encoder, the WASM runtime or the host glue; a decoder that emits a convincing but wrong picture; byte patterns a decoder can place inside pixel data (serve output with its real content type and `nosniff`); look-alike characters in opted-in metadata (escape them when you display them); the `max_time` limit, a backstop that bounds nothing if the host's ticker is starved; viewer bugs on unusual valid output. The full list is in [`ARCHITECTURE.md`](ARCHITECTURE.md), section 3, "What this does not cover".

```mermaid
flowchart LR
  in["any file"] --> dec["decoder VM<br/>no capabilities"]
  dec -- "IR frames" --> ver{{"verifier<br/>strict · canonical · bounded"}}
  ver --> enc["encoder VM<br/>only ever sees verified IR"]
  enc --> out["a file that fits your constraints"]
  ver -. "violation" .-> rej["typed rejection"]
```

| Milestone | Scope |
|---|---|
| M1 — 0.1.x | Images (PNG, JPEG, GIF, WebP, BMP, baseline TIFF) rebuilt as a new file in the output format your policy names or the kind's default, each output offered once its encoder passes its gate: constraints with fit by default, multi-page and animated input accepted or refused, never cut, ordered alternatives, HEIC, HEIF and AVIF refused by name, EXIF orientation always applied, metadata none by default (kept in the file or returned externally), resource model (measurement pending) |
| M2 — 0.2.x | PDF, **without rasterization**: page content executed into a safe vector/text/image subset |
| M3 — 0.3.x | Audio, video and the rest |

Every format ships a **CVE regression corpus**: harmless reproductions of the major past attacks on that media class, each of which must come out rejected or disarmed on every host.

## Building it: the autonomous setup

A hierarchy of agents runs the project unattended through GitHub issues, one worktree and one PR per epic. Humans answer design questions and merge releases.

```mermaid
flowchart TB
  owner(["owner<br/>answers kind:human issues, merges releases"]) --- cond["conductor"]
  cond --> lead["lead (one per epic)"]
  cond --> plan["planner"]
  cond -. "escalation" .-> exp["strategist · architect · expert · curator"]
  lead --> impl["implementer · writer · researcher · cve-lab"]
  lead --> rev["review-arch · review-sec · review-dx"]
```

Prerequisites (owner actions): a GitHub repository `OffworldNexus/opencdr` with `origin` set, `gh` authenticated, `uv`, `cargo` (and `make setup` for the WASM target), Node 22.

```console
$ gh repo create OffworldNexus/opencdr --private --source . --remote origin --push
$ opencode          # in this directory
> /start            # conductor boots: tracker bootstrap, then the loop
```

| Command | Effect |
|---|---|
| `/start` | start or resume the loop (autopilot on) |
| `/status` | milestones, epics in flight, what waits on you (read-only) |
| `/human` | tell the conductor you answered `kind:human` issues or reviewed PRs |
| `/pause` | autopilot off after the current step |
| `/replan` | ask the strategist to replan an epic or milestone |
| `/curate` | run the curator now (dead code, factorisation, tech debt) |
| `/cve <class>` | sweep the CVE corpus for `image`, `pdf`, `audio`, `video` or `container` |

What waits on you first: validate [`TESTING_PLAN.md`](TESTING_PLAN.md) and answer the batched design questions; both are filed as issues by `.opencode/bin/bootstrap`. Rules for every agent: [`AGENTS.md`](AGENTS.md). Architecture and the security argument: [`ARCHITECTURE.md`](ARCHITECTURE.md).

## Develop

```console
$ make help          # every target
$ make fast-check    # per-task gate
$ make check         # epic gate
$ make wiring        # fails while a gate (cve, budgets, e2e-hosts, fuzz, wasm) is still a stub
```

Never call `python`, `python3` or `pip`: use `uv run --no-project` and `uvx --offline`.

## License

OpenCDR is licensed under Apache-2.0 — see [`LICENSE`](LICENSE). That licence alone sets the terms for using, copying, modifying and distributing OpenCDR, including in closed-source commercial products.

> [!NOTE]
> **Ethical-use request — NOT part of the licence.** We ask that OpenCDR is not used to cause harm to people. This is a non-binding request: it adds no condition to Apache-2.0, it restricts no commercial or closed-source use, and it does not promise that harm is prevented.
>
> Voluntary invitation, never a requirement: if you want to go further, you may pledge to compensate harm caused through your use of OpenCDR, for example by giving USD 1 million each month to one person living under the poverty line, chosen by a fair random draw.
