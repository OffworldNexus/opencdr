# Output

What `opencdr` prints at each level, in which colours, and when colour is switched off. The words carry every meaning; colour only marks them.

=== "CLI"

    ```console
    $ opencdr disarm photo.png -o clean.png --kind image --max-dimensions 2048x2048 -v
    $ opencdr disarm photo.png -o clean.png --kind image --max-dimensions 2048x2048 -q
    $ opencdr --color never disarm photo.png -o clean.png --kind image --max-dimensions 2048x2048
    ```

The commands above need `opencdr` installed as in the [quickstart](../quickstart.md). The docs show plain text, because a page cannot show colour; a terminal shows the same words coloured.

!!! warning "Nothing is released yet"
    Levels, colours and the variables below are the design target until the first release settles them.

## What a run prints

The first command prints this on standard error, the same words a pipe receives (plain text, run with `NO_COLOR` set):

```console
$ NO_COLOR=1 opencdr disarm photo.png -o clean.png --kind image --max-dimensions 2048x2048 -v
ok[disarmed]: wrote 2048x1536 png, 901,109 bytes, to the output file
note[fitted]: a page was fitted to its box; written at 2048x1536
note[output]: default output format: png (webp is not offered in this build)
note[encoder]: png-inhouse 0.0.0
limits
  max_input_bytes   256 MiB
  max_ir_bytes      256 MiB
  max_output_bytes  256 MiB
  max_memory        128 MiB per VM
  max_fuel          2^38 units (274,877,906,944) per VM
  max_time          30 s per attempt
```

The `ok` line is the result. It says what was written, its size and where it went; it never names a path. The sizes and byte counts in these examples depend on the input file, so another photo gives other numbers. Each `note[code]` line says what changed; the codes are `matched`, `fitted`, `background`, `color`, `metadata`, `output` and `encoder`.

```mermaid
flowchart LR
  cmd["command output:<br/>result, notes, errors, help"] --> render["render: one per stream<br/>mode and width"]
  render --> sink["sink: the only writer"]
  sink --> out["stdout: image bytes only, never styled"]
  sink --> err["stderr: result, notes, errors"]
```

## Levels

`-q` and `-v` belong to `disarm`. Every other command prints its product at every level.

| Level | On success | On a refusal or a usage error |
|---|---|---|
| `-q` | nothing; standard output carries only the bytes | the error, in full: what, why and the change |
| default | the result line, then the notes of what changed | the same error, in full |
| `-v` | the default, plus `note[encoder]` and the `limits` the matched alternative ran under | the same error, in full |

A refusal, a usage error and an I/O error are always printed in full, whatever the level. Exit statuses do not change with the level.

## Palette

Each role has one style. A pipe or a file gets none of them unless `--color always` asks for them.

| Role | Colour | Used for |
|---|---|---|
| error | bold red | the word `error` of a refusal or usage error |
| ok | green | the word `ok` of the result line |
| note | cyan | the word `note` of a note |
| code | bold underline | a code in its brackets, such as `[dimensions-exceeded]` |
| key | bold | `why:`, `change:`, `valid …:`, `limits` and the other headings |
| number | magenta | a limit, a size, a count or a figure |
| hint | dimmed | `did you mean …?` and `(not measured)` |
| text | none | values and sentences |

`opencdr help` lists the same roles under `colours`, each in its own style.

## When colour is on

Each stream decides alone, and an explicit `--color` beats every variable:

| `--color` | Terminal | Pipe or file |
|---|---|---|
| `never` | plain | plain |
| `always` | coloured, even under `NO_COLOR` | coloured, even under `NO_COLOR` (for `less -R`) |
| `auto` (the default) | the variables below decide | plain |

`always` is the only way to put colour into a pipe or a file; the text is the plain text with its codes added, never reflowed. Under `auto` on a terminal, the first variable that matches decides, in this order:

| Variable | Effect |
|---|---|
| `NO_COLOR` | plain, when set to a value that is not empty |
| `CLICOLOR_FORCE` | coloured, when set to a value other than `0`; a terminal only, a pipe stays plain |
| `CLICOLOR` | plain, when set to `0` |
| `TERM=dumb` | plain |

Without any of them, a terminal is coloured.

## Standard output

With `disarm`, standard output carries the image bytes and nothing else, and they are never styled; `--color always` colours the text of `budget` and `help` on standard output, and the result, notes and errors on standard error. `disarm` refuses to write the image to a terminal: that is a usage error, exit `2`, raised before any input is read, even with `--color always`.

## What the text cannot do

Every text the command prints passes the verifier's own text table first. A character that table does not allow, such as an escape, a bidirectional override or a line separator, is printed as U+FFFD, and no span is longer than 512 characters. So a policy file, a command line or a library message cannot move the cursor, set a title or a link, or rewrite a line. The result line and the notes never name a path or repeat input bytes.

## Where next

- [Quickstart](../quickstart.md): the three commands from the shell and from each library.
- [Rejections](rejections.md): every refusal code, its exit status and the change that fixes it.
- [Policy](../policy.md): every key the flags and `policy.toml` take.
