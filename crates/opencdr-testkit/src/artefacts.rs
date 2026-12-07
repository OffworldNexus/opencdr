//! The guest modules the tests load. `scripts/wasm.sh` builds them once into `dist/guests` (`make wasm`, `make guests`, and
//! `make rs-test` when the inputs changed); the script owns every build flag, and the tests read the fixed paths and never
//! build. A missing module is a typed error naming the command that builds it, never a silent skip.

use std::path::{Path, PathBuf};

/// The directory the built guest modules live in, relative to the workspace root.
pub const GUESTS_DIR: &str = "dist/guests";

/// One guest module the tests load.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Guest {
    /// The PNG and APNG encoder: the encoder role, with no PNG reader linked (ADR-0002 decision 7).
    PngEncoder,
    /// The PNG decoder: the decoder role, with the `png` reader.
    PngDecoder,
    /// The TIFF encoder: the in-house baseline writer, one classic little-endian TIFF per verified stream (ADR-0002
    /// decision 7). Built for the tests only: the `opencdr` crate does not embed it yet.
    TiffEncoder,
    /// The baseline JPEG encoder: `jpeg-encoder` 0.7.1 behind the IR (ADR-0002 decision 7). Built for the tests only.
    JpegEncoder,
    /// The JPEG decoder: the Rust glue over libjpeg-turbo 3.2.1 (ADR-0001 decision 9, docs/design/images-ir.md section 4.3).
    /// Built for the tests only; its archive is built by `make c-guest` before `scripts/wasm.sh` links it.
    JpegDecoder,
    /// The identify module.
    Identify,
    /// The hostile test decoder (`tests/guests/opencdr-hostile`).
    Hostile,
}

impl Guest {
    /// The file name of the module under [`GUESTS_DIR`].
    #[must_use]
    pub const fn file_name(self) -> &'static str {
        match self {
            Self::PngEncoder => "png-encoder.wasm",
            Self::PngDecoder => "png-decoder.wasm",
            Self::TiffEncoder => "tiff-encoder.wasm",
            Self::JpegEncoder => "jpeg-encoder.wasm",
            Self::JpegDecoder => "jpeg-decoder.wasm",
            Self::Identify => "identify.wasm",
            Self::Hostile => "hostile.wasm",
        }
    }
}

/// The workspace root: the directory above `crates/`.
#[must_use]
pub fn workspace_root() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    root.canonicalize().unwrap_or(root)
}

/// The directory the guest modules live in.
#[must_use]
pub fn guests_dir() -> PathBuf {
    workspace_root().join(GUESTS_DIR)
}

/// The path of `guest`'s module under [`guests_dir`].
#[must_use]
pub fn guest_path(guest: Guest) -> PathBuf {
    guests_dir().join(guest.file_name())
}

/// The bytes of `guest`'s module, read from [`guests_dir`].
///
/// # Errors
///
/// A message naming the commands that build the module, when the file cannot be read.
pub fn guest_bytes(guest: Guest) -> Result<Vec<u8>, String> {
    let path = guest_path(guest);
    std::fs::read(&path).map_err(|err| {
        format!(
            "cannot read {}: {err}; build the modules with `make guests` (or `bash scripts/wasm.sh`); `make rs-test` builds them when they are missing or stale",
            path.display()
        )
    })
}
