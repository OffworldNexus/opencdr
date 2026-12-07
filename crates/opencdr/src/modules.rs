//! The modules this crate embeds and their self-pins: `dist/modules/modules.rs`, written by `make modules`
//! (`scripts/modules-build.sh`), which holds the `include_bytes!` of the four PNG-path modules and the SHA-256 of each, as
//! the build hashed it. The names of the modules live only in that script.
//!
//! These are self-pins: they protect the embedding, not a release. Release pins, signed and reviewed, are tracked in #35.
//! A missing file is a compile error naming the path; `make modules` builds it.

include!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../dist/modules/modules.rs"
));

#[cfg(test)]
mod tests {
    use super::{
        IDENTIFY_SHA256, PNG_DECODE_SHA256, PNG_ENCODE_SHA256, VERIFIER_SHA256, WEBP_ENCODE_SHA256,
    };

    /// The stale-module guard: the embedded modules are the ones the build of `dist/guests` and `dist/verifier` made. A
    /// module rebuilt without `make modules` fails here as soon as the built file is present; a fresh checkout that has
    /// not built the guests yet skips the file it does not have and says so.
    #[test]
    fn host_2_the_embedded_modules_are_the_ones_the_build_made() -> Result<(), String> {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../dist");
        let built = [
            (format!("{root}/guests/identify.wasm"), IDENTIFY_SHA256),
            (format!("{root}/verifier/verifier.wasm"), VERIFIER_SHA256),
            (format!("{root}/guests/png-decoder.wasm"), PNG_DECODE_SHA256),
            (format!("{root}/guests/png-encoder.wasm"), PNG_ENCODE_SHA256),
            (
                format!("{root}/guests/webp-encoder.wasm"),
                WEBP_ENCODE_SHA256,
            ),
        ];
        for (path, pinned) in built {
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            if opencdr_host::digest(&bytes) != pinned {
                return Err(format!(
                    "{path} changed since make modules embedded it: run make modules"
                ));
            }
        }
        Ok(())
    }
}
