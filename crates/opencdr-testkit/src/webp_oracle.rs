//! The batch oracle of the WebP tests (dev and test only, never shipped): libwebp, through Pillow, decodes every still the
//! tests wrote, in one `uv` run. A lossless still must decode to exactly the samples the IR held; a lossy still must
//! decode, at exactly its size. The script is `crates/opencdr-testkit/oracle/webp_readers.py`, the one copy of it. A failure
//! is an error naming the reader's output; nothing is skipped.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::workspace_root;

/// One still the oracle must read.
pub enum Case {
    /// A lossless still: libwebp must decode it to exactly these packed 8-bit samples.
    Exact {
        /// The file's bytes.
        webp: Vec<u8>,
        /// Width in pixels.
        width: u32,
        /// Height in pixels.
        height: u32,
        /// Channels per pixel: 3 or 4.
        channels: usize,
        /// The samples the verified IR held, packed row by row.
        samples: Vec<u8>,
    },
    /// A lossy still: libwebp must decode it at exactly this size.
    Decodes {
        /// The file's bytes.
        webp: Vec<u8>,
        /// Width in pixels.
        width: u32,
        /// Height in pixels.
        height: u32,
    },
}

/// Runs the batch oracle over `cases` in a scratch directory named after `name`, and fails unless the oracle reports every
/// case it was given.
///
/// # Errors
///
/// A message naming what the oracle refused, or that it could not run (`uv` missing, the script missing).
pub fn check(name: &str, cases: &[Case]) -> Result<(), String> {
    if cases.is_empty() {
        return Err("the oracle was given no case".into());
    }
    let dir = std::env::temp_dir().join(format!("opencdr-webp-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|err| format!("cannot create {}: {err}", dir.display()))?;
    let result = run(&dir, cases);
    let _ = fs::remove_dir_all(&dir);
    result
}

/// Writes the files and the manifest into `dir`, runs the script over them and reads its verdict.
fn run(dir: &Path, cases: &[Case]) -> Result<(), String> {
    let mut manifest = String::new();
    let mut exact = 0_usize;
    let mut decodes = 0_usize;
    for (index, case) in cases.iter().enumerate() {
        match case {
            Case::Exact {
                webp,
                width,
                height,
                channels,
                samples,
            } => {
                let webp_path = dir.join(format!("case-{index}.webp"));
                let raw_path = dir.join(format!("case-{index}.raw"));
                write(&webp_path, webp)?;
                write(&raw_path, samples)?;
                manifest.push_str(&format!(
                    "E\t{}\t{width}\t{height}\t{channels}\t{}\n",
                    webp_path.display(),
                    raw_path.display()
                ));
                exact = exact.saturating_add(1);
            }
            Case::Decodes {
                webp,
                width,
                height,
            } => {
                let webp_path = dir.join(format!("case-{index}.webp"));
                write(&webp_path, webp)?;
                manifest.push_str(&format!("D\t{}\t{width}\t{height}\n", webp_path.display()));
                decodes = decodes.saturating_add(1);
            }
        }
    }
    let manifest_path = dir.join("manifest.tsv");
    write(&manifest_path, manifest.as_bytes())?;
    let script = workspace_root().join("crates/opencdr-testkit/oracle/webp_readers.py");
    let output = Command::new("uv")
        .args(["run", "--no-project"])
        .arg(&script)
        .arg(&manifest_path)
        .output()
        .map_err(|err| format!("cannot start uv for the WebP oracle: {err}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    if !output.status.success() {
        return Err(format!(
            "the WebP oracle refused the output:\n{stdout}{stderr}"
        ));
    }
    let expected = format!("OK exact={exact} decoded={decodes}");
    if stdout.lines().any(|line| line == expected) {
        Ok(())
    } else {
        Err(format!(
            "the WebP oracle checked other than every still: wanted `{expected}`, got:\n{stdout}"
        ))
    }
}

/// Writes `bytes` to `path`, naming the path on failure.
fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    fs::write(path, bytes).map_err(|err| format!("cannot write {}: {err}", path.display()))
}
