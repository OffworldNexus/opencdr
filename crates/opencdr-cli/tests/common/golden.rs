//! Golden text: the expected output of a case, kept in `tests/golden/<id>.<stream>.txt` (plain) and `.ansi` (styled).
//! `matches` compares the actual text with the file; on a mismatch it writes the actual text beside it as `<path>.actual`
//! and names the first differing line. A change is accepted by moving that file over the golden one. No environment
//! variable is read.

use std::path::{Path, PathBuf};

use opencdr_cli::{Env, Terminal};

use super::{Outcome, PIPES, PLAIN, drive};

/// A standard error that is a terminal, 80 columns wide.
const TERMINAL: Terminal = Terminal {
    stdin: false,
    stdout: false,
    stderr: true,
    stdout_width: None,
    stderr_width: Some(80),
};

/// A standard output that is a terminal, 80 columns wide.
const STDOUT_TERMINAL: Terminal = Terminal {
    stdin: false,
    stdout: true,
    stderr: false,
    stdout_width: Some(80),
    stderr_width: None,
};

/// The same terminal under `NO_COLOR`.
const NO_COLOUR: Env = Env {
    no_color: true,
    term_dumb: false,
    clicolor_force: false,
    clicolor_off: false,
};

/// The stream a golden case prints its text on.
#[derive(Clone, Copy)]
enum Printed {
    /// Standard output: `budget`, the help.
    Stdout,
    /// Standard error: the messages.
    Stderr,
}

/// One case in the three ways of design §8: pipes, the terminal, and the terminal under `NO_COLOR`. Pipes and the terminal
/// match their golden files; no escape byte reaches a pipe or `NO_COLOR`; and the terminal without its colour is the
/// plain text, line for line. Every way gives the same status and the same text on both streams. The text is standard
/// error's.
///
/// # Errors
///
/// The first assertion that fails, named.
pub fn three_ways(id: &str, args: &[&str], input: &[u8]) -> Result<(), String> {
    ways(id, args, input, Printed::Stderr)
}

/// The same three ways for a command whose text is standard output (`budget`, the help): the terminal is a standard
/// output that is a terminal, 80 columns wide.
///
/// # Errors
///
/// The first assertion that fails, named.
pub fn three_ways_stdout(id: &str, args: &[&str]) -> Result<(), String> {
    ways(id, args, b"", Printed::Stdout)
}

fn ways(id: &str, args: &[&str], input: &[u8], printed: Printed) -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden");
    let (terminal, ext) = match printed {
        Printed::Stdout => (STDOUT_TERMINAL, "stdout"),
        Printed::Stderr => (TERMINAL, "stderr"),
    };
    let pipes = drive(args, input, PLAIN, PIPES);
    let styled = drive(args, input, PLAIN, terminal);
    let plain = drive(args, input, NO_COLOUR, terminal);
    if pipes.status != styled.status || styled.status != plain.status {
        return Err(format!("{id}: the three ways exit differently"));
    }
    // The stream a case does not print on stays empty in every way. The text on the other stream is compared below.
    let silent = |outcome: &Outcome| match printed {
        Printed::Stdout => outcome.stderr.is_empty(),
        Printed::Stderr => outcome.stdout.is_empty(),
    };
    if ![&pipes, &styled, &plain]
        .iter()
        .all(|outcome| silent(outcome))
    {
        return Err(format!(
            "{id}: a case wrote on the stream it does not print on"
        ));
    }
    let (pipe_text, styled_text, plain_text) = (
        text(&pipes, printed),
        text(&styled, printed),
        text(&plain, printed),
    );
    matches(&dir.join(format!("{id}.{ext}.txt")), &pipe_text)?;
    matches(&dir.join(format!("{id}.{ext}.ansi")), &styled_text)?;
    if !styled_text.contains('\u{1b}') {
        return Err(format!("{id}: the terminal's text carries no colour"));
    }
    if has_escape(&pipes) || has_escape(&plain) {
        return Err(format!("{id}: an escape byte reached a pipe or NO_COLOR"));
    }
    if strip_sgr(&styled_text) != plain_text {
        return Err(format!(
            "{id}: the terminal's text without its colour is not the plain text"
        ));
    }
    Ok(())
}

/// The text a case printed on `printed`.
fn text(outcome: &Outcome, printed: Printed) -> String {
    match printed {
        Printed::Stdout => String::from_utf8_lossy(&outcome.stdout).into_owned(),
        Printed::Stderr => outcome.stderr.clone(),
    }
}

/// Whether either stream of a run carries an escape byte.
fn has_escape(outcome: &Outcome) -> bool {
    outcome.stdout.contains(&0x1b) || outcome.stderr.contains('\u{1b}')
}

/// Compares `actual` with the golden file at `path`.
///
/// # Errors
///
/// A message naming the file, the first differing line and where the actual text was written.
pub fn matches(path: &Path, actual: &str) -> Result<(), String> {
    let expected = std::fs::read_to_string(path).unwrap_or_default();
    if expected == actual {
        return Ok(());
    }
    let written = actual_path(path);
    std::fs::write(&written, actual)
        .map_err(|error| format!("cannot write {}: {error}", written.display()))?;
    let line = expected
        .lines()
        .zip(actual.lines())
        .position(|(left, right)| left != right)
        .unwrap_or_else(|| expected.lines().count().min(actual.lines().count()));
    Err(format!(
        "{} differs from the actual text at line {}; the actual text is in {}",
        path.display(),
        line.saturating_add(1),
        written.display()
    ))
}

/// The path a mismatch writes the actual text to: the golden file's name with `.actual` added.
fn actual_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".actual");
    PathBuf::from(name)
}

/// The text with its SGR sequences (`ESC [ … m`, and any other CSI) removed. The palette writes nothing else.
#[must_use]
pub fn strip_sgr(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        // A CSI sequence: `[`, then parameter and intermediate bytes, then one final byte in `@` to `~`.
        for next in chars.by_ref() {
            if ('@'..='~').contains(&next) && next != '[' {
                break;
            }
        }
    }
    out
}
