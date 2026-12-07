//! Writing the output file. A file is written to a temporary file in the same directory, synced, and renamed onto the
//! target, so a reader never sees half of it and a failure leaves the target as it was. The target is refused when it is
//! a symbolic link, not a regular file, the input itself, or an existing file without `--force`. Standard output is the
//! sink's (`Sink::image`), never this module's.

use std::path::{Path, PathBuf};

use crate::args::usage;
use crate::exit::{Failure, io_message};
use crate::input::same_file;
use crate::render::{Label, Sink, Text};

/// Checks an output file before the input is read: the refusals that need no bytes.
///
/// # Errors
///
/// A usage error for a target that is the input, a symbolic link, not a regular file, or an existing file without
/// `force`; an I/O error for a metadata read that fails.
pub fn check_target(target: &Path, input: Option<&Path>, force: bool) -> Result<(), Failure> {
    if input.is_some_and(|input| same_file(target, input)) {
        return Err(refused(
            "the output is the input file",
            "name a different output with -o",
        ));
    }
    match std::fs::symlink_metadata(target) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(refused(
            "the output is a symbolic link",
            "name a regular file with -o",
        )),
        Ok(metadata) if !metadata.is_file() => Err(refused(
            "the output is not a regular file",
            "name a regular file with -o",
        )),
        Ok(_) if !force => Err(refused(
            "the output exists",
            "pass --force to replace it, or name another output",
        )),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(Failure::io(io_message("the output cannot be inspected"))),
    }
}

/// A usage error of the output file, with its change.
fn refused(what: &'static str, change: &'static str) -> Failure {
    Failure::usage(usage(what).row(Label::CHANGE, Text::plain(change)))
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
            .map_err(|_| Failure::io(io_message("the output could not be moved into place")))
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
    target.with_file_name([".", name.as_str(), ".partial"].concat())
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
        Failure::io(io_message(
            "the output's temporary file could not be created; check its directory",
        ))
    })?;
    Sink::file(&mut file, bytes)
        .and_then(|()| file.sync_all())
        .map_err(|_| Failure::io(io_message("the output could not be written")))
}
