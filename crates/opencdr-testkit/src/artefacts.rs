//! The guest modules the tests load. `make rs-test` builds them once into `dist/guests` through the `build-guests` binary
//! (`scripts/guests-build.sh`), with the flags of this crate's root; the tests read the fixed paths and never build. A
//! missing module is a typed error naming the command that builds it, never a silent skip.

use std::path::{Path, PathBuf};

use crate::{
    PNG_DECODER_FEATURES, PNG_DECODER_FLAGS, PNG_ENCODER_FEATURES, PNG_ENCODER_FLAGS,
    TIFF_ENCODER_FLAGS, WASM_FLAGS, build_guest_wasm,
};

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
    /// The identify module.
    Identify,
    /// The hostile test decoder (`tests/guests/opencdr-hostile`).
    Hostile,
}

impl Guest {
    /// Every guest, in build order.
    pub const ALL: [Self; 5] = [
        Self::PngEncoder,
        Self::PngDecoder,
        Self::TiffEncoder,
        Self::Identify,
        Self::Hostile,
    ];

    /// The cargo package the module is built from.
    #[must_use]
    pub const fn package(self) -> &'static str {
        match self {
            Self::PngEncoder | Self::PngDecoder => "opencdr-guest-png",
            Self::TiffEncoder => "opencdr-guest-tiff",
            Self::Identify => "opencdr-guest-identify",
            Self::Hostile => "opencdr-hostile",
        }
    }

    /// The file name of the module under [`GUESTS_DIR`].
    #[must_use]
    pub const fn file_name(self) -> &'static str {
        match self {
            Self::PngEncoder => "png-encoder.wasm",
            Self::PngDecoder => "png-decoder.wasm",
            Self::TiffEncoder => "tiff-encoder.wasm",
            Self::Identify => "identify.wasm",
            Self::Hostile => "hostile.wasm",
        }
    }

    /// The codegen and link flags the module is built with.
    #[must_use]
    pub const fn flags(self) -> &'static str {
        match self {
            Self::PngEncoder => PNG_ENCODER_FLAGS,
            Self::TiffEncoder => TIFF_ENCODER_FLAGS,
            Self::PngDecoder | Self::Hostile => PNG_DECODER_FLAGS,
            Self::Identify => WASM_FLAGS,
        }
    }

    /// The cargo features the module is built with (empty for the default set).
    #[must_use]
    pub const fn features(self) -> &'static str {
        match self {
            Self::PngEncoder => PNG_ENCODER_FEATURES,
            Self::PngDecoder => PNG_DECODER_FEATURES,
            Self::TiffEncoder | Self::Identify | Self::Hostile => "",
        }
    }

    /// The name of the target directory the module is built in, so each role keeps its own build cache.
    fn slug(self) -> &'static str {
        self.file_name().trim_end_matches(".wasm")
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
/// A message naming the command that builds the module, when the file cannot be read.
pub fn guest_bytes(guest: Guest) -> Result<Vec<u8>, String> {
    let path = guest_path(guest);
    std::fs::read(&path).map_err(|err| {
        format!(
            "cannot read {}: {err}; run `make rs-test` (it builds {GUESTS_DIR} when missing or stale) or `make guests`",
            path.display()
        )
    })
}

/// Builds every guest module into [`guests_dir`], one cargo run at a time, each in its own target directory. Only the
/// build tool calls this; a test reads the result with [`guest_bytes`].
///
/// # Errors
///
/// The first module that fails to build (its cargo stderr), or a file the build cannot write.
pub fn build_all() -> Result<(), String> {
    let dir = guests_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|err| format!("cannot create {}: {err}", dir.display()))?;
    for guest in Guest::ALL {
        let target = workspace_root()
            .join("target")
            .join("wasm-guests")
            .join(guest.slug());
        let built = build_guest_wasm(guest.package(), guest.flags(), guest.features(), &target)?;
        install(&built, &guest_path(guest))?;
    }
    Ok(())
}

/// Copies a built module to its final name through a temporary file, so a reader never sees a partial module.
fn install(from: &Path, to: &Path) -> Result<(), String> {
    let partial = to.with_extension("wasm.partial");
    std::fs::copy(from, &partial).map_err(|err| {
        format!(
            "cannot copy {} to {}: {err}",
            from.display(),
            partial.display()
        )
    })?;
    std::fs::rename(&partial, to).map_err(|err| format!("cannot install {}: {err}", to.display()))
}
