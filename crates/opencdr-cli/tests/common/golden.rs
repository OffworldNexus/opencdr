//! Golden text: the expected output of a case, kept in `tests/golden/<id>.<stream>.txt` (plain) and `.ansi` (styled).
//! `matches` compares the actual text with the file; on a mismatch it writes the actual text beside it as `<path>.actual`
//! and names the first differing line. A change is accepted by moving that file over the golden one. No environment
//! variable is read.

use std::path::{Path, PathBuf};

use opencdr_cli::{Env, Terminal};

use super::{PIPES, PLAIN, drive};

/// A standard error that is a terminal, 80 columns wide.
const TERMINAL: Terminal = Terminal {
    stdin: false,
    stdout: false,
    stderr: true,
    stdout_width: None,
    stderr_width: Some(80),
};

/// The same terminal under `NO_COLOR`.
const NO_COLOUR: Env = Env {
    no_color: true,
    term_dumb: false,
    clicolor_force: false,
    clicolor_off: false,
};

/// One case in the three ways of design §8: pipes, the terminal, and the terminal under `NO_COLOR`. Pipes and the terminal
/// match their golden files; no escape byte reaches a pipe or `NO_COLOR`; and the terminal without its colour is the
/// plain text, line for line. Every way gives the same status and standard output.
///
/// # Errors
///
/// The first assertion that fails, named.
pub fn three_ways(id: &str, args: &[&str], input: &[u8]) -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden");
    let pipes = drive(args, input, PLAIN, PIPES);
    let styled = drive(args, input, PLAIN, TERMINAL);
    let plain = drive(args, input, NO_COLOUR, TERMINAL);
    if pipes.status != styled.status || styled.status != plain.status {
        return Err(format!("{id}: the three ways exit differently"));
    }
    if pipes.stdout != styled.stdout || styled.stdout != plain.stdout {
        return Err(format!(
            "{id}: the three ways write different standard output"
        ));
    }
    matches(&dir.join(format!("{id}.stderr.txt")), &pipes.stderr)?;
    matches(&dir.join(format!("{id}.stderr.ansi")), &styled.stderr)?;
    if !styled.stderr.contains('\u{1b}') {
        return Err(format!("{id}: the terminal's error carries no colour"));
    }
    if pipes.stderr.contains('\u{1b}') || plain.stderr.contains('\u{1b}') {
        return Err(format!("{id}: an escape byte reached a pipe or NO_COLOR"));
    }
    if strip_sgr(&styled.stderr) != plain.stderr {
        return Err(format!(
            "{id}: the terminal's text without its colour is not the plain text"
        ));
    }
    Ok(())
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
