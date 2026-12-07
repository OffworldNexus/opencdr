//! The CLI tests' helpers: a driver for `run` over injected streams, a reader that records whether input was read, and
//! the PNG fixtures (real files written by the testkit's PNG writer). Nothing here is a mock: `run` is the real command
//! and the modules it loads are the embedded ones.

#![allow(
    dead_code,
    reason = "each test binary uses a different subset of these helpers"
)]

use std::ffi::OsString;
use std::io::Read;

use opencdr_cli::{Env, Streams, Terminal, run};
use opencdr_testkit::pngs;

pub mod golden;

/// What one run of the command wrote and returned.
pub struct Outcome {
    /// The exit status.
    pub status: u8,
    /// Everything written to standard output.
    pub stdout: Vec<u8>,
    /// Everything written to standard error, as text.
    pub stderr: String,
}

/// Runs `args` with `stdin` as standard input and the given environment and terminals.
pub fn drive(args: &[&str], stdin: &[u8], env: Env, terminal: Terminal) -> Outcome {
    let mut input: &[u8] = stdin;
    drive_with(args, &mut input, env, terminal)
}

/// Runs `args` with an arbitrary standard input (a probe, for the tests that must show it is never read).
pub fn drive_with(args: &[&str], stdin: &mut dyn Read, env: Env, terminal: Terminal) -> Outcome {
    let argv: Vec<OsString> = args.iter().map(OsString::from).collect();
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let status = {
        let mut streams = Streams {
            stdin,
            stdout: &mut stdout,
            stderr: &mut stderr,
            terminal,
        };
        run(&env, &argv, &mut streams)
    };
    Outcome {
        status,
        stdout,
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
    }
}

/// The environment of a plain run: no colour variable is set (`const`, so every field is named).
pub const PLAIN: Env = Env {
    no_color: false,
    term_dumb: false,
    clicolor_force: false,
    clicolor_off: false,
};

/// Every stream is a pipe or a file: no terminal, no width.
pub const PIPES: Terminal = Terminal {
    stdin: false,
    stdout: false,
    stderr: false,
    stdout_width: None,
    stderr_width: None,
};

/// A standard input that records each read and returns nothing: the proof that no input was read.
#[derive(Default)]
pub struct Probe {
    /// The number of reads made.
    pub reads: usize,
}

impl Read for Probe {
    fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
        self.reads = self.reads.saturating_add(1);
        Ok(0)
    }
}

/// The text planted in a PNG's text chunk. It must never appear in any output of the command.
pub const MARKER: &str = "OPENCDR-MARKER-7f3a9c";

/// A grey 8-bit PNG of `width × height`, with a text chunk that carries [`MARKER`].
#[must_use]
pub fn marked_png(width: u32, height: u32) -> Vec<u8> {
    let pixels: Vec<u8> = (0..width.saturating_mul(height)).map(sample).collect();
    let mut text = b"Comment\0".to_vec();
    text.extend_from_slice(MARKER.as_bytes());
    let chunk = pngs::chunk(b"tEXt", &text);
    pngs::build((width, height), (0, 8), false, &pixels, &[chunk])
}

/// A grey 8-bit PNG of `width × height` with no text.
#[must_use]
pub fn grey_png(width: u32, height: u32) -> Vec<u8> {
    let pixels: Vec<u8> = (0..width.saturating_mul(height)).map(sample).collect();
    pngs::build((width, height), (0, 8), false, &pixels, &[])
}

/// The pixels a grey PNG of `width × height` carries, in the order [`grey_png`] wrote them.
#[must_use]
pub fn grey_samples(width: u32, height: u32) -> Vec<u8> {
    (0..width.saturating_mul(height)).map(sample).collect()
}

/// The RGB pixels a grey input comes out as: `channels = auto` keeps RGB unless the source has alpha (design §1), so each
/// grey sample is written as three equal channels.
#[must_use]
pub fn rgb_of_grey(grey: &[u8]) -> Vec<u8> {
    grey.iter()
        .flat_map(|sample| [*sample, *sample, *sample])
        .collect()
}

/// The sample at `index` of every grey fixture: a ramp that wraps at 256, so no two neighbours are equal.
#[must_use]
pub fn sample(index: u32) -> u8 {
    u8::try_from(index.wrapping_mul(5).wrapping_add(3) % 256).unwrap_or(0)
}
