//! The batch oracle of the JPEG tests (dev and test only, never shipped): Pillow, which decodes with libjpeg-turbo, checks
//! every file in one `uv` run. The script is `crates/opencdr-testkit/oracle/jpeg_readers.py`, the one copy of it. A failure
//! is an error naming the oracle's output; nothing is skipped.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::workspace_root;

/// One JPEG and what the source it was encoded from holds.
pub struct Case {
    /// The file's bytes.
    pub jpeg: Vec<u8>,
    /// The source samples, row by row (8 bits): one channel for gray, three for RGB.
    pub raw: Vec<u8>,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Channels in the source: 1 (gray) or 3 (RGB).
    pub channels: u8,
    /// The PSNR the decode must reach, in dB. A regression floor: the encoder's own quality, not a claim of fidelity.
    pub psnr_floor: f64,
    /// The edge limit: the mean absolute error the last column and last row may show (see the script).
    pub edge_limit: f64,
}

/// Runs the batch oracle over `cases` in a scratch directory named after `name`, and fails unless the oracle reports every
/// file it was given.
///
/// # Errors
///
/// A message naming what the oracle refused, or that it could not run (`uv` missing, the script missing).
pub fn check(name: &str, cases: &[Case]) -> Result<(), String> {
    if cases.is_empty() {
        return Err("the oracle was given no case".into());
    }
    let dir = std::env::temp_dir().join(format!("opencdr-jpeg-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|err| format!("cannot create {}: {err}", dir.display()))?;
    let result = run(&dir, cases);
    let _ = fs::remove_dir_all(&dir);
    result
}

/// Writes the files and the manifest into `dir`, runs the script over them and reads its verdict.
fn run(dir: &Path, cases: &[Case]) -> Result<(), String> {
    let mut manifest = String::new();
    for (index, case) in cases.iter().enumerate() {
        let jpeg_path = dir.join(format!("case-{index}.jpg"));
        let raw_path = dir.join(format!("case-{index}.raw"));
        write(&jpeg_path, &case.jpeg)?;
        write(&raw_path, &case.raw)?;
        manifest.push_str(&format!(
            "J\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            jpeg_path.display(),
            raw_path.display(),
            case.width,
            case.height,
            case.channels,
            case.psnr_floor,
            case.edge_limit,
        ));
    }
    let manifest_path = dir.join("manifest.tsv");
    write(&manifest_path, manifest.as_bytes())?;
    let script = workspace_root().join("crates/opencdr-testkit/oracle/jpeg_readers.py");
    let output = Command::new("uv")
        .args(["run", "--no-project", "--with", "pillow", "--with", "numpy"])
        .arg(&script)
        .arg(&manifest_path)
        .output()
        .map_err(|err| format!("cannot start uv for the batch oracle: {err}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    if !output.status.success() {
        return Err(format!(
            "the batch oracle refused the output:\n{stdout}{stderr}"
        ));
    }
    let expected = format!("OK files={} pages={}", cases.len(), cases.len());
    if stdout.lines().any(|line| line == expected) {
        Ok(())
    } else {
        Err(format!(
            "the oracle checked other than every file: wanted `{expected}`, got:\n{stdout}"
        ))
    }
}

/// Writes `bytes` to `path`, naming the path on failure.
fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    fs::write(path, bytes).map_err(|err| format!("cannot write {}: {err}", path.display()))
}
