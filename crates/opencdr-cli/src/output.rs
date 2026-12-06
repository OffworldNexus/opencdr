//! Writing the output. A file is written to a temporary file in the same directory, synced, and renamed onto the target,
//! so a reader never sees half of it and a failure leaves the target as it was. The target is refused when it is a
//! symbolic link, not a regular file, the input itself, or an existing file without `--force`.

use std::io::Write;
use std::path::{Path, PathBuf};

use crate::args::usage;
use crate::exit::Failure;
use crate::input::{io, same_file};

/// Checks an output file before the input is read: the refusals that need no bytes.
///
/// # Errors
///
/// A usage error for a target that is the input, a symbolic link, not a regular file, or an existing file without
/// `force`; an I/O error for a metadata read that fails.
pub fn check_target(target: &Path, input: Option<&Path>, force: bool) -> Result<(), Failure> {
    if input.is_some_and(|input| same_file(target, input)) {
        return Err(Failure::Usage(usage(
            "the output is the input file\n  change: name a different output with -o",
        )));
    }
    match std::fs::symlink_metadata(target) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(Failure::Usage(usage(
            "the output is a symbolic link\n  change: name a regular file with -o",
        ))),
        Ok(metadata) if !metadata.is_file() => Err(Failure::Usage(usage(
            "the output is not a regular file\n  change: name a regular file with -o",
        ))),
        Ok(_) if !force => Err(Failure::Usage(usage(
            "the output exists\n  change: pass --force to replace it, or name another output",
        ))),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(Failure::Io(io("the output cannot be inspected"))),
    }
}

/// Writes `bytes` to `target` through a temporary file beside it, then renames it onto the target. The temporary file
/// is created exclusively with mode `0600` on Unix, synced before the rename, and removed on any failure.
///
/// # Errors
///
/// An I/O error for any step that fails; the temporary file is removed first.
pub fn write_file(target: &Path, bytes: &[u8]) -> Result<(), Failure> {
    let partial = partial_path(target);
    let outcome = write_partial(&partial, bytes).and_then(|()| {
        std::fs::rename(&partial, target)
            .map_err(|_| Failure::Io(io("the output could not be moved into place")))
    });
    if outcome.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    outcome
}

/// The temporary path of a target: `.<name>.partial` in the same directory.
#[must_use]
pub fn partial_path(target: &Path) -> PathBuf {
    let name = target
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "output".to_owned());
    target.with_file_name(format!(".{name}.partial"))
}

fn write_partial(partial: &Path, bytes: &[u8]) -> Result<(), Failure> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(partial).map_err(|_| {
        Failure::Io(io(
            "the output's temporary file could not be created; check its directory",
        ))
    })?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|_| Failure::Io(io("the output could not be written")))
}

/// Writes `bytes` to standard output.
///
/// # Errors
///
/// An I/O error when standard output cannot take the bytes.
pub fn write_stdout(stdout: &mut dyn Write, bytes: &[u8]) -> Result<(), Failure> {
    stdout
        .write_all(bytes)
        .and_then(|()| stdout.flush())
        .map_err(|_| Failure::Io(io("standard output could not be written")))
}
