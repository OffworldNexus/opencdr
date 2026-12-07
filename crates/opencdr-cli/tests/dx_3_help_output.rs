//! DX-3 (the output reads well, in colour or not) for the text a command prints on standard output: the overview, a
//! command's help, the budget and the version. Each golden case runs three ways (pipes, an 80-column terminal, that
//! terminal under `NO_COLOR`). The layout is the renderer's: prose wraps to the stream, tables are aligned by tabled and
//! wrapped by textwrap, so at every width the styled text is its plain text once its styles are stripped, every line
//! closes the styles it opens, and a stream too narrow for a table loses no text.

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_macros,
    reason = "a test drives the command over injected streams and writes no file"
)]

mod common;

use common::golden::{strip_sgr, three_ways_stdout};
use common::{PIPES, PLAIN, drive};
use opencdr_cli::{Env, Terminal};

type TestResult = Result<(), String>;

/// The overview (`help` with no topic) on standard output, in three ways.
#[test]
fn dx_3_the_overview_is_its_golden_text_in_three_ways() -> TestResult {
    three_ways_stdout("dx_3_overview", &["help"])
}

/// A command's help, from `help TOPIC`, in three ways. `disarm -h` is the same text (dx_1 pins that).
#[test]
fn dx_3_the_help_of_a_command_is_its_golden_text_in_three_ways() -> TestResult {
    three_ways_stdout("dx_3_help_disarm", &["help", "disarm"])
}

/// DX-3: the version is one plain line, on a pipe and on a terminal alike. It has no styled word, so it carries no colour.
#[test]
fn dx_3_the_version_is_one_plain_line_on_a_pipe_and_on_a_terminal() -> TestResult {
    let terminal = Terminal {
        stdout: true,
        stdout_width: Some(80),
        ..Terminal::default()
    };
    let expected = format!("opencdr {}\n", env!("CARGO_PKG_VERSION"));
    for (env, terminal) in [(PLAIN, PIPES), (PLAIN, terminal)] {
        let outcome = drive(&["--version"], b"", env, terminal);
        if outcome.status != 0 || outcome.stdout != expected.as_bytes() {
            return Err(format!(
                "the version said {:?}",
                String::from_utf8_lossy(&outcome.stdout)
            ));
        }
    }
    Ok(())
}

/// The commands whose standard output the layout checks print: the budget, the overview, and each topic's help.
const RUNS: [&[&str]; 4] = [
    &["budget", "image", "4000x3000"],
    &["help"],
    &["help", "disarm"],
    &["help", "budget"],
];

/// The styled and the `NO_COLOR` standard output of `args` on a terminal `width` columns wide (`None`: no width).
fn both_ways(args: &[&str], width: Option<u16>) -> (String, String) {
    let terminal = Terminal {
        stdout: true,
        stdout_width: width,
        ..Terminal::default()
    };
    let styled = drive(args, b"", PLAIN, terminal);
    let plain = drive(
        args,
        b"",
        Env {
            no_color: true,
            ..Env::default()
        },
        terminal,
    );
    (
        String::from_utf8_lossy(&styled.stdout).into_owned(),
        String::from_utf8_lossy(&plain.stdout).into_owned(),
    )
}

/// Whether every line ends with no style open. The palette's styles are bold, dim, underline and a colour; each turns on
/// with its SGR parameter and off with its own (`22` bold and dim, `24` underline, `39` the colour), and `0` turns all
/// off. The state is tracked per line, so a style that wraps must close on the line it opens.
fn every_line_closes(text: &str) -> bool {
    text.lines().all(|line| {
        let mut open: Vec<u16> = Vec::new();
        for escape in line.split('\u{1b}').skip(1) {
            let Some((sgr, _)) = escape.split_once('m') else {
                continue;
            };
            let Some(params) = sgr.strip_prefix('[') else {
                continue;
            };
            for code in params
                .split(';')
                .map(|code| code.parse::<u16>().unwrap_or(0))
            {
                match code {
                    0 => open.clear(),
                    22 => open.retain(|on| *on != 1 && *on != 2),
                    24 => open.retain(|on| *on != 4),
                    39 => open.retain(|on| !(30..=37).contains(on) && !(90..=97).contains(on)),
                    on => open.push(on),
                }
            }
        }
        open.is_empty()
    })
}

/// A command line, copied as it is: the usage and the examples are never wrapped (design §1).
fn is_command_line(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("opencdr ") || line.starts_with("cat ")
}

/// The characters of `text` that are not spaces, sorted: the same characters in any order. A wrapped cell reads across its
/// lines, so a key continued on a later line comes after the next row's words; no character is lost or added.
fn non_space(text: &str) -> String {
    let mut chars: Vec<char> = text.chars().filter(|c| !c.is_whitespace()).collect();
    chars.sort_unstable();
    chars.into_iter().collect()
}

/// DX-3: at 40 and at 100 columns, each line of prose and of a table fits the stream, except a command line, which is
/// copied as it is. Stripped of its styles the text is the plain text, each line closes its styles, and at 40 columns
/// the text is longer than at 100 (the tables and the prose wrap).
#[test]
fn dx_3_the_help_wraps_its_prose_to_the_stream_at_40_and_100_columns() -> TestResult {
    for args in RUNS {
        let (wide, wide_plain) = both_ways(args, Some(100));
        let (narrow, narrow_plain) = both_ways(args, Some(40));
        if strip_sgr(&wide) != wide_plain || strip_sgr(&narrow) != narrow_plain {
            return Err(format!("{args:?}: styled minus styles is not plain"));
        }
        if !every_line_closes(&narrow) || !every_line_closes(&wide) {
            return Err(format!("{args:?}: a line leaves a style open"));
        }
        for line in narrow_plain.lines() {
            if !is_command_line(line) && line.chars().count() > 40 {
                return Err(format!("{args:?}: a line is over 40 columns: {line:?}"));
            }
        }
        for line in wide_plain.lines() {
            if !is_command_line(line) && line.chars().count() > 100 {
                return Err(format!("{args:?}: a line is over 100 columns: {line:?}"));
            }
        }
        if narrow_plain.lines().count() <= wide_plain.lines().count() {
            return Err(format!("{args:?}: nothing wrapped at 40 columns"));
        }
    }
    Ok(())
}

/// DX-3 (ARCH-3): a stream too narrow for a table keeps every word of the text. At 2 and at 20 columns the styled text is
/// its plain text once stripped, each line closes its styles, and the characters that are not spaces are the ones
/// printed with no width.
#[test]
fn dx_3_a_narrow_stream_loses_no_text() -> TestResult {
    for args in RUNS {
        let (_, wide_plain) = both_ways(args, None);
        for width in [2, 20] {
            let (styled, plain) = both_ways(args, Some(width));
            if strip_sgr(&styled) != plain {
                return Err(format!(
                    "{args:?} at {width} columns: styled minus styles is not plain"
                ));
            }
            if !every_line_closes(&styled) {
                return Err(format!(
                    "{args:?} at {width} columns: a line leaves a style open"
                ));
            }
            if non_space(&plain) != non_space(&wide_plain) {
                return Err(format!("{args:?} at {width} columns: text was lost"));
            }
        }
    }
    Ok(())
}

/// DX-3: at 40 columns a value that wraps continues under its first line's value column: the budget's `max_fuel` value
/// starts at the column of its first line, and the line after it starts at the same column.
#[test]
fn dx_3_a_wrapped_value_continues_under_its_first_line_at_40_columns() -> TestResult {
    let (_, plain) = both_ways(&["budget", "image", "4000x3000"], Some(40));
    let lines: Vec<&str> = plain.lines().collect();
    let first = lines
        .iter()
        .position(|line| line.contains("2^36"))
        .ok_or("no line carries the max_fuel value")?;
    let column = lines
        .get(first)
        .and_then(|line| line.find("2^36"))
        .ok_or("the max_fuel value is not on its line")?;
    let continued = lines
        .get(first.saturating_add(1))
        .ok_or("the max_fuel value has no continuation")?;
    let text_at = continued.len().saturating_sub(continued.trim_start().len());
    if text_at != column {
        return Err(format!(
            "the continuation {continued:?} starts at column {text_at}, not {column}"
        ));
    }
    Ok(())
}
