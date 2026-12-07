---
status: Proposed (reviewed by review-dx, review-sec, review-arch; Q1-Q3 open)
owner: architect
issue: "#294 (task A, clap, landed; tasks B and C below)"
---
# CLI output: one document model, one renderer

Every text the `opencdr` command prints is a typed `Doc` built by command logic and turned into text by **one** renderer; layout, alignment and wrapping are done by libraries (tabled, textwrap; anstyle for styles), never by hand. Colour is semantic and decided per stream; plain output is the styled output without escape codes, column for column. Exit statuses (0/1/2/3/4), rejection codes and the `what / why / change` shape (ADR-0001, ADR-0002) do not change.

```mermaid
flowchart LR
  main["main (composition root)<br/>env, IsTerminal, widths"] --> run["command logic<br/>disarm, budget, help, usage"]
  lib["opencdr: Rejected, UsageError,<br/>FileError, Note, Limits"] -->|"explain.rs (typed accessors)"| doc
  run -->|builds| doc["Doc: Blocks, each with at: Verbosity"]
  doc --> r["render(doc, verbosity, Look{mode, width})<br/>tabled + textwrap + anstyle"]
  pol["colour::mode(choice, env, is_terminal)"] --> r
  r --> sink["Sink: the only writer"]
  sink --> err["stderr: messages, notes, result"]
  sink --> out["stdout: image bytes (never styled), budget, help"]
```

## 1. Document model (`render/doc.rs`)

Fields are private; builders are the only way in. `Verbosity` stays in `args.rs` (`Quiet < Normal < Verbose`, `Ord`).

```rust
pub(crate) enum Role { Text, Error, Ok, Note, Hint, Key, Number, Code }
pub(crate) struct Text(Vec<Span>);   // one line; Span { role: Role, text: Cow<'static, str> }
impl Text {
    fn plain(t: impl Into<Cow<'static, str>>) -> Self;  fn of(role: Role, t: impl Into<Cow<'static, str>>) -> Self;
    fn then(self, role: Role, t: impl Into<Cow<'static, str>>) -> Self;  fn and(self, other: Text) -> Self;
}
pub(crate) enum Level { Error }                                  // tag word `error`; `ok` and `note` come with their producers (task C)
pub(crate) struct Label(Cow<'static, str>);                      // WHY, CHANGE, KEY, EXAMPLE, VALID, valid_of("topics")
pub(crate) struct Row { label: Option<Label>, text: Text, items: Vec<Row> }   // items: one INDENT deeper
pub(crate) struct Message { level: Level, code: Cow<'static, str>, what: Text, rows: Vec<Row> }
impl Message {
    fn new(level: Level, code: impl Into<Cow<'static, str>>, what: Text) -> Self;
    fn row(self, label: Label, text: Text) -> Self;   // `why: …`, `change: …`, `valid topics: disarm, budget`
    fn hint(self, text: Text) -> Self;                // unlabelled Hint row: `did you mean disarm?`
    fn nested(self, head: Text, rows: Vec<Row>) -> Self;  // one alternative of no-alternative-accepted
}
pub(crate) enum Block { Message(Message), Code(Vec<Text>),             // task B
                        Line(Text), Pairs(Vec<(Text, Text)>), Table(Table), Section(Text, Doc) } // task C: a section's blocks are a Doc, so the verbosity filter is the same at every depth
pub(crate) struct Table(Vec<Vec<Text>>);                         // rows of cells; no header row yet (no table needs one)
pub(crate) struct Shown { at: Verbosity, block: Block }
pub(crate) struct Doc(Vec<Shown>);   // Doc::new().with(Verbosity::Quiet, Block::Message(m))
```

**Text is safe by construction.** Every span replaces each character that `opencdr_ir::tables::text::class` does not class `Allowed` with U+FFFD. That table is the pinned, proven table the verifier uses for metadata text, so this covers C0, DEL, C1, `\n`, bidi overrides and isolates, zero-width characters, U+2028/2029 and tag characters. It also cuts a span at 512 characters with `…`. The palette is therefore the only source of escape sequences, and multi-line output is `Block`s and `Row`s, never a line break in a span. Typed words still enter through `shown()` (40 or fewer printable ASCII bytes).

**Message layout.** The head is the level tag, then `[`, the code, `]: ` and `what`. Each row is `label: text`, or the bare text for a hint. The renderer wraps each line with `textwrap` over the spans, painting each wrapped line from the spans it covers, so a style closes on the line it opens (`initial_indent` and `subsequent_indent` are both `INDENT`), and indents nested `items` with `textwrap::indent`. No label is padded to a column, and a continuation line never indents by label width. A lone `valid …:` list is one row joined with `, `, which textwrap wraps; it is never one line per item. Plain text therefore stays `error[code]: what` / `  why: …` / `  change: …`, byte-identical to `Rejected::render()` on every host (R6, Q2). `Code` lines are never wrapped: they are commands to copy, indented by `INDENT` only.

## 2. Palette (`render/palette.rs`)

Meaning is carried by words (`error[`, `ok[`, `note[`, `why:`, `change:`), never by hue alone, so no role depends on telling red from green or blue from cyan.

| Role | anstyle style | Used for |
|---|---|---|
| Error | bold red | the `error` tag |
| Ok | green | the `ok` tag of the result line |
| Note | cyan | the `note` tag |
| Code | bold underline, default colour | `dimensions-exceeded`, `usage`, `matched` between the brackets |
| Key | bold | `why:`, `change:`, `valid …:`, `example:`, section headings, key columns |
| Number | magenta | limits, sizes, counts, figures (spans the CLI builds) |
| Hint | dimmed | `did you mean …?`, `(not measured)` |
| Text | none | values and sentences |

`warn` (bold yellow) is added with its first producer, not before. `palette::style(role, mode)` returns `Style::new()` for every role in `Mode::Plain`, and that style renders as the empty string, so plain output has zero escape bytes by construction. `palette::LEGEND` feeds the overview's `colours` section (task C), each word shown in its own style. The public page `docs/reference/output.md` (task C, under 130 lines, with this diagram, §3 and §4) carries the same table.

## 3. Colour decision (`render/colour.rs`)

```rust
pub(crate) enum ColorChoice { Auto, Always, Never }  // global --color WHEN, default auto
pub(crate) enum Mode { Styled, Plain }
pub(crate) struct Look { mode: Mode, width: Option<u16> }
pub(crate) const fn mode(choice: ColorChoice, env: Env, is_terminal: bool) -> Mode
```

**Precedence.** A stream that is not a terminal is **Plain, whatever is asked** (HOST-3; Q1 may lift this for `--color always`). On a terminal, `never` gives Plain and `always` gives Styled. Under `auto`, the first match wins: `NO_COLOR` (set, non-empty) gives Plain, then `CLICOLOR_FORCE` (set, not `0`) gives Styled, then `CLICOLOR=0` gives Plain, then `TERM=dumb` gives Plain; otherwise Styled. The rule runs once per stream, so stdout and stderr are decided independently. `width` is that stream's terminal width; `None`, for a pipe, means never wrap.

**Inputs.** Only `main` reads them. `Env` gains `clicolor_force` and `clicolor_off`. `Terminal` gains `stdout_width` and `stderr_width: Option<u16>`, filled by `terminal_size::terminal_size_of` per stream. Both derive `Default`, and test literals take `..Default::default()`. On Windows, `main` enables virtual-terminal processing (`anstyle-query`); a console that refuses counts as no terminal.

**Usage errors before parsing.** A usage error prints before parsing succeeds, so `cli::color_choice(words)` reads `--color` with a second clap parse under `ignore_errors(true)`, never by hand. An invalid value is a usage error naming `auto, always, never`, taken from `get_possible_values`. The sink never uses `anstream::AutoStream`, because it reads the environment itself.

## 4. Verbosity filter

The renderer drops each `Shown` whose `at` is above the run's verbosity; errors are always `Quiet`. `-q` and `-v` belong to `disarm`. Every other command prints its product (budget, help, version, completions) at every level.

| `disarm` | `-q` | default | `-v` adds |
|---|---|---|---|
| disarmed | nothing | `ok[disarmed]: wrote 2048x1536 png, 48 KiB, to the output file` (or `to standard output`; `3 pages`), then the notes of what changed in the output: matched, fitted, background, colour, metadata, default output | `note[encoder]`; the `limits` Pairs of the matched alternative |
| refused, usage, I/O, internal | the error: what, why, change, each alternative's reason (Q3) | same | same |

The result line comes only from the verified output (geometry, format, byte length) and never names a path. Encoder name and version are host constants, and they still pass through `Text`. One `limits_pairs(&Limits)` serves both `-v` and `budget`. `--debug` is not added: measured fuel and memory per VM need the host to report them first (F3).

## 5. Layout libraries

The decisive requirement is ANSI-aware width, so styled and plain layouts are identical.
- **`tabled`** (MIT, `default-features = false, features = ["std", "ansi"]`) lays out Pairs and Tables. With `ansi`, papergrid measures only `ansitok` text tokens (`util::string::get_line_width`). It brings papergrid, ansi-str, ansitok and unicode-width, and no terminal crate. Cells are wrapped before tabled sees them, by textwrap over the spans (see *Constants*), and each column is narrowed by its widest cell first until the table fits. tabled's own `Width::wrap` is not used: with `keep_words` it leaves the break space at the start of a continuation line whenever a line fills its column exactly. Settings: `Style::empty()`, `Padding::zero()`, and a right padding of `GAP` on every column but the last.
- **`textwrap`** (MIT, `default-features = false, features = ["unicode-width"]`; the defaults pull `icu_segmenter`) lays out lines and messages. Its `core::display_width` skips ANSI escapes, as its doc examples assert.
- **Rejected:** `comfy-table`, whose ANSI-aware `custom_styling` forces `tty`, which pulls in crossterm and a second colour system. Also rejected: laying out plain text and re-inserting the styles afterwards, a fragile mapping we would own.
- **Also used:** `anstyle` (already locked through clap) and `terminal_size` (MIT OR Apache-2.0, `main` only). The FFI `unsafe` in `terminal_size` and in `anstyle-query` is recorded in `Cargo.toml`, next to the `clap_lex` note.
- **Constants.** `render/layout.rs` holds the layout constants: `INDENT: &str = "  "` (the textwrap prefix, never a width), `GAP: usize = 2`, and `MIN_TABLE_WIDTH = 20`: a stream narrower than that prints its tables unwrapped, so a column too narrow for its words never loses them. The renderer trims each line's trailing whitespace, since tabled pads the last column. Escapes close before that padding, so both modes stay equal.

## 6. Lint enforcement

`crates/opencdr-cli/clippy.toml` replaces the root file, so it **repeats** the root's four `allow-*-in-tests` keys; a missing key fails the existing tests' clippy run. The crate root adds `#![deny(clippy::disallowed_methods, clippy::disallowed_macros)]`.

**Task B bans** the macros `print`, `println`, `eprint`, `eprintln`, `write`, `writeln` and `dbg`. It also bans these methods:
- `std::io::Write::{write, write_all, write_fmt, flush}`
- `std::io::{copy, stdin, stdout, stderr}`
- `std::fs::write`
- `std::process::{exit, Command::spawn, Command::output, Command::status}`
- `std::env::{var, var_os, vars, vars_os, args, args_os}`
- `IsTerminal::is_terminal` and `terminal_size_of`

**Task C bans** `std::format`, `std::format_args`, `str::repeat` and `std::iter::{repeat, repeat_n}`, once every text is a `Doc`. If clippy does not resolve the re-export, the `alloc::` paths are listed too. With no `format!`, no width specifier such as `{:<19}` can exist.

**Exemptions.** Production code exempts exactly five sites with `#[expect(clippy::disallowed_methods, reason = …)]`, never module-wide: `Sink::emit` (the one writer of text; `doc`, `fail` and `script` go through it), `Sink::image`, `Sink::file`, and in `main.rs` the composition root's `host` (it reads the environment and the terminals) and, on Windows only, its `columns` helper (it reads a console's width). An `expect` fails the build when its lint stops firing, so the bans prove they are live. Integration-test crate roots allow both lints. Hand spacing, such as `push(' ')` in a loop, is left to review.

## 7. Slices (every file under 500 LOC, every function at most 6 args)

**Task B: model, renderer, sink, `--color`, every error path.** It is blocked by the human validation of DX-3 and DX-4 (§8).
- **New files:**
  - `render/{mod, doc (~180), palette (~60), colour (~80), layout (~180), sink (~90)}.rs`
  - `explain.rs` (~150), which turns `Rejected`, `UsageError` and `FileError` into Messages from their accessors. Reasons become nested rows, `hint` a hint row and `valid` a `valid:` row. No string is parsed.
- **Library accessors** (each `Display` is rebuilt from them, so the wording stays with its owner):
  - `opencdr-policy`: `Reason` moves to `rejected/reason.rs` (`rejected.rs` is at 499 LOC) and gains `what()` and `why()`; `UsageError` gains `detail()`.
  - `opencdr-policy-file`: `FileError` gains `what()` and `change()`.
- **CLI changes:**
  - `exit::Failure` holds a `Message`, `args::usage` returns one, and `shown` returns `Text`.
  - `cli/usage.rs` and `policies.rs` build typed Messages, and `unknown option` gains `change: run opencdr help <command> for its options`.
  - Global `--color`.
  - `input.rs`, `output.rs` (via `Sink::file`), `dispatch.rs`, the failure paths of `disarm.rs` and `budget.rs`, `streams.rs` and `main.rs` are migrated.
  - `Sink` bundles the streams, both `Look`s and the verbosity, so `disarm::finish` has 4 args.
  - `usage_style.rs` and the three `fail`/`say` copies are deleted.
- **What is not yet migrated** (help, overview, version, budget rows, notes) travels unchanged as `Block::Code` lines, so nothing is dead or bypassed.
- **Sink rules:** `Sink::image` takes no `Look` and refuses a terminal stdout; it keys on `Terminal.stdout`, never on colour. Completions go through `Sink::script`, which writes through `Sink::emit`.

**Task C: results, notes, budget, help, goldens, docs.**
- `Note::code()` and `Note::text()` (`crates/opencdr/src/notes.rs`), with `Display` = `note[{code}]: {text}`.
- The result line and the `-v` blocks.
- `budget`: a `Table` of the model's rows plus the `budgets` Pairs. A per-VM table waits for its owning type (F2).
- Help: `disarm -h` and `help disarm` both go through `help::topic`, which shows clap's `render_long_help()` lines as `Block::Code`. The overview's own parts become Docs: usage and examples, the exit `Table` (`exit::TABLE`), `environment` (§3) and `colours` (`LEGEND`).
- The task C lints and the goldens.
- `docs/reference/output.md` and its nav entry, the `valid:` row in `rejections.md`'s usage example, and the CHANGELOG.

## 8. Golden tests and stories

Goldens run through `run` over injected streams with real PNG fixtures; no internal API is exported for tests. Each case runs three ways:
- (a) pipes → `golden/<id>.<stream>.txt`
- (b) an 80-column terminal → `.ansi`
- (c) the same terminal under `NO_COLOR`

**Assertions:**
1. (a) and (b) match their files.
2. (a) and (c) contain no `\x1b`.
3. (b) with SGR stripped equals (c). `common/golden.rs` strips with its own few lines.
4. A rejection's (a) equals `render()` from `Engine::disarm(..)` (R6).

On a mismatch, `matches(path, actual)` writes `<path>.actual` and names the first differing line. A change is accepted with `mv`, and no environment variable is read. Test names carry their story (`dx_3_…`, `dx_4_…`, `host_3_…`, `res_4_…`).

**Cases.** B ships one usage error and one rejection. C adds the usage errors (unknown option, unknown command, bad value, bad `--color`), the rejections `dimensions-exceeded`, `unsupported-format`, `output-not-available` and `no-alternative-accepted`, a disarmed run at `-q`, default and `-v`, `budget`, the overview and `help disarm`. It also adds hostile spans (a bidi override, OSC 8 `\x1b]8;;x\x07`, `\u{9d}`) through a policy file's echoed value, and forced colour with a terminal stdout and no `-o`, which still exits 2. Text asserts that a golden now pins are removed.

**Proposed `TESTING_PLAN.md` stories** (`human:review`, gating task B):
- **DX-3 Output reads well, in colour or not:** On a terminal, the CLI marks errors, results, notes, hints, setting names, values and codes with documented colours, and the words alone still carry every meaning. In a pipe or a file, under the standard no-colour conventions, or with the colour flag off, the same words appear in the same columns with no colour codes. Nothing from the file, a policy file or the command line can move the cursor, reorder a line or rewrite the terminal.
- **DX-4 Quiet, default, verbose:** Quiet prints nothing on success and every error in full. The default adds one result line (what was written, and where to) and what changed in it. Verbose adds the encoder and the limits the run used. Every other command prints its product at every level.

## 9. Security

If every text source is hostile (a policy file's echoed value, the command line, a library message), the worst the CLI can write to a terminal is text that the verifier's own `Allowed` table admits, plus U+FFFD and the palette's SGR sequences, in spans of at most 512 characters. Nothing can move the cursor, set a title or hyperlink, reorder a line or hide text. Image bytes reach stdout only through `Sink::image`, keyed on `Terminal.stdout`. Rejections name no input bytes (ADR-0001). The alternative `name` stays safe only while `value::valid_name` limits it to `[A-Za-z0-9_.-]`; loosening that rule needs a security review.

## 10. Requirements

**R1** Only `Sink` writes; clippy refuses any other write. **R2** No layout code; `INDENT` and `GAP` are the only layout constants. **R3** Plain output has zero escape bytes, and stripping the styled output gives the plain output. **R4** A pipe is never coloured; §3 applies per stream. **R5** Each verbosity shows exactly §4. **R6** A rejection's plain text equals `render()`, and exit statuses and codes are unchanged. **R7** Every span passes the `Allowed` table and the 512-character cap. **R8** Usage errors come from typed accessors. **R9** The palette is listed in `help` and in `docs/reference/output.md`. **R10** `make deny` passes, and `cargo tree -i` shows no new crate in a guest.

## 11. Owner questions

- **Q1. Should forced colour reach a pipe?** (a) `--color always` colours a pipe (for `less -R`), and `CLICOLOR_FORCE` stays terminal-only; (b) never. **Recommendation: (a).** B ships (b) until the owner decides.
- **Q2. How are rejection rows laid out?** (a) unaligned `  why: …` / `  change: …`, identical to every binding's `render()`; (b) a tabled label column (`why:    …`), which changes the documented text on every host or splits the CLI from the bindings. **Recommendation: (a).**
- **Q3. What does `no-alternative-accepted` print at the default verbosity?** (a) every alternative's reason and `change:` (IMG-10, `render()`); (b) only the first, with the rest at `-v`. **Recommendation: (a).** Each alternative has its own remedy.

## Review Resolution

- **Blockers.**
  - Lint (sec): §6 and the four `#[expect]` sites. A separate sink crate was rejected as ceremony.
  - TESTING_PLAN gate (arch): it now gates B.
  - Q1 pre-decided (arch, dx): B ships pipe-safe and Q1 stays open.
  - Library text (arch): typed accessors, and `Reason` moves to `reason.rs`. A shared structured view inside `render()` was not adopted; R6's equality test guards the shape instead.
- **Majors, resolved:** bidi and invisible characters (§1), the result line and `-q` (§4), dead variants in B, one help route on clap's text, #33 and arity (§7), `Code` never wrapped (§1), duplicate asserts (§8).
- **Minors, resolved:** hues (§2), the span cap, OSC cases, the `unsafe` note, `limits_pairs`, the `environment` section, unknown-option `change:`, `Verbosity` in `args.rs`, our own SGR stripper, and no `AutoStream`.
- **Deferred:** Note wording (`a page was fitted`, `field(s)`) is F4, because tests pin today's text.
