//! The batch oracle of the TIFF tests (dev and test only, never shipped): independent readers check every page of every
//! file in one `uv` run. tifffile reads every page (every layout, 16-bit samples exact); Pillow reads the pages it reads
//! exactly (8-bit layouts and gray 16-bit). The script is `crates/opencdr-testkit/oracle/readers.py`, the one copy of it.
//! A failure is an error naming the reader's output; nothing is skipped.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::workspace_root;

/// One TIFF file and the pages it must hold, in order.
pub struct Case {
    /// The file's bytes.
    pub tiff: Vec<u8>,
    /// The pages the file must hold.
    pub pages: Vec<Expect>,
}

/// One expected page: the little-endian samples the IR held, and the page's geometry.
pub struct Expect {
    /// The samples, little-endian, as the verified IR holds them.
    pub raw: Vec<u8>,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Samples per pixel.
    pub channels: u8,
    /// Bits per sample.
    pub bits: u8,
}

/// Runs the batch oracle over `cases` in a scratch directory named after `name`, and fails unless the oracle reports every
/// file and every page it was given.
///
/// # Errors
///
/// A message naming what the oracle refused, or that it could not run (`uv` missing, the script missing).
pub fn check(name: &str, cases: &[Case]) -> Result<(), String> {
    if cases.is_empty() {
        return Err("the oracle was given no case".into());
    }
    let dir = std::env::temp_dir().join(format!("opencdr-tiff-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|err| format!("cannot create {}: {err}", dir.display()))?;
    let result = run(&dir, cases);
    let _ = fs::remove_dir_all(&dir);
    result
}

/// Writes the files and the manifest into `dir`, runs the script over them and reads its verdict.
fn run(dir: &Path, cases: &[Case]) -> Result<(), String> {
    let mut manifest = String::new();
    let mut pages = 0_usize;
    let mut pillow = 0_usize;
    for (index, case) in cases.iter().enumerate() {
        let tiff_path = dir.join(format!("case-{index}.tif"));
        write(&tiff_path, &case.tiff)?;
        manifest.push_str(&format!("T\t{}\n", tiff_path.display()));
        for (page_index, page) in case.pages.iter().enumerate() {
            let raw_path = dir.join(format!("case-{index}-p{page_index}.raw"));
            write(&raw_path, &page.raw)?;
            let by_pillow = page.bits == 8 || page.channels == 1;
            manifest.push_str(&format!(
                "P\t{}\t{}\t{}\t{}\t{}\t{}\n",
                raw_path.display(),
                page.width,
                page.height,
                page.channels,
                page.bits,
                u8::from(by_pillow)
            ));
            pages = pages.saturating_add(1);
            pillow = pillow.saturating_add(usize::from(by_pillow));
        }
    }
    let manifest_path = dir.join("manifest.tsv");
    write(&manifest_path, manifest.as_bytes())?;
    let script = workspace_root().join("crates/opencdr-testkit/oracle/readers.py");
    let output = Command::new("uv")
        .args([
            "run",
            "--no-project",
            "--with",
            "tifffile",
            "--with",
            "numpy",
            "--with",
            "pillow",
        ])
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
    let expected = format!("OK files={} pages={pages} pillow={pillow}", cases.len());
    if stdout.lines().any(|line| line == expected) {
        Ok(())
    } else {
        Err(format!(
            "the oracle checked other than every page: wanted `{expected}`, got:\n{stdout}"
        ))
    }
}

/// Writes `bytes` to `path`, naming the path on failure.
fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    fs::write(path, bytes).map_err(|err| format!("cannot write {}: {err}", path.display()))
}
