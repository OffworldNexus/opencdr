//! Reading the input: never more than the largest `max_input_bytes` of the run's alternatives, plus one byte, so the
//! host's own `input-bytes-exceeded` decides, and a device or a pipe that never ends costs bounded memory.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::args::usage;
use crate::exit::{Failure, io_message};
use crate::render::{Label, Text};

/// Reads at most `cap + 1` bytes from `source`. `hint` is the expected length (a regular file's size), used only to
/// size the buffer, and never more than the cap.
///
/// # Errors
///
/// The `std::io::Error` of the read.
pub fn read_capped(source: &mut dyn Read, cap: u64, hint: u64) -> std::io::Result<Vec<u8>> {
    let limit = cap.saturating_add(1);
    let capacity = usize::try_from(hint.min(limit)).unwrap_or(0);
    let mut bytes = Vec::with_capacity(capacity);
    source.take(limit).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// The input of a run: the named file, or standard input when none is named or `-` is. A file is opened once; its size
/// (when it is a regular file) sizes the buffer.
///
/// # Errors
///
/// A usage error when a named file cannot be opened, an I/O error when a read fails.
pub fn read_input(path: Option<&str>, stdin: &mut dyn Read, cap: u64) -> Result<Vec<u8>, Failure> {
    match path {
        Some(path) if path != "-" => {
            let mut file = File::open(path).map_err(|_| {
                Failure::usage(usage("cannot read the input file").row(
                    Label::CHANGE,
                    Text::plain(
                        "pass an existing, readable file as INPUT, or pipe it to standard input",
                    ),
                ))
            })?;
            let hint = match file.metadata() {
                Ok(metadata) if metadata.is_file() => metadata.len(),
                _ => 0,
            };
            read_capped(&mut file, cap, hint)
                .map_err(|_| Failure::io(io_message("the input file could not be read")))
        }
        _ => read_capped(stdin, cap, 0)
            .map_err(|_| Failure::io(io_message("standard input could not be read"))),
    }
}

/// The file a path names, for the input check of the output: `true` when both paths name the same file.
#[must_use]
pub fn same_file(left: &Path, right: &Path) -> bool {
    match (std::fs::canonicalize(left), std::fs::canonicalize(right)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::read_capped;

    /// A stream that never ends: the read must stop at the cap, whatever the source holds.
    #[test]
    fn read_capped_stops_one_byte_past_the_cap_on_a_stream_that_never_ends() -> Result<(), String> {
        let mut endless = std::io::repeat(7);
        let bytes = read_capped(&mut endless, 1024, 0).map_err(|error| error.to_string())?;
        if bytes.len() != 1025 {
            return Err([
                "read ",
                bytes.len().to_string().as_str(),
                " bytes for a 1024-byte cap",
            ]
            .concat());
        }
        Ok(())
    }

    /// A short source is read whole, and a hint never sizes the buffer past the cap.
    #[test]
    fn read_capped_reads_a_short_source_whole() -> Result<(), String> {
        let mut short: &[u8] = b"abc";
        let bytes =
            read_capped(&mut short, 1 << 20, u64::MAX).map_err(|error| error.to_string())?;
        if bytes != b"abc" {
            return Err("a short source was not read whole".to_owned());
        }
        Ok(())
    }
}
