//! HOST-2, HOST-3 and DX-1 through the real binary: a pipe in and a pipe out disarm a PNG whose output decodes to the same
//! pixels; the quickstart's first command runs verbatim (DX-1: with no output format, it writes PNG and says so) and fits a
//! 4000×3000 photo to 2048×1536; a policy file means the flags;
//! flags override the file; `--or` names the alternative that matched; the input is read to its cap, never past it, from
//! a file, a device and standard input; and an output is written safely (temporary file, no symlink, no clobber).

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_macros,
    reason = "a test drives the command over injected streams and may write to a child process"
)]

mod common;

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use common::{grey_png, grey_samples, rgb_of_grey};
use opencdr_testkit::oracle;

type TestResult = Result<(), String>;

/// The binary this package builds.
const BIN: &str = env!("CARGO_BIN_EXE_opencdr");

/// Runs the binary with `args` and `stdin`, which is closed after it is written. Returns the status, standard output and
/// standard error.
fn opencdr(args: &[&str], stdin: &[u8]) -> Result<(i32, Vec<u8>, String), String> {
    use std::io::Write;
    let mut child = Command::new(BIN)
        .args(args)
        .env_remove("NO_COLOR")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("cannot start opencdr: {error}"))?;
    {
        let mut pipe = child.stdin.take().ok_or("no standard input pipe")?;
        // A command that rejects its usage closes its input unread: a broken pipe here is that outcome.
        let _ = pipe.write_all(stdin);
    }
    let output = child
        .wait_with_output()
        .map_err(|error| format!("opencdr did not finish: {error}"))?;
    Ok((
        output.status.code().unwrap_or(-1),
        output.stdout,
        String::from_utf8_lossy(&output.stderr).into_owned(),
    ))
}

/// A scratch path under the test target directory, with any earlier file of that name and its partial removed, so a run
/// starts from nothing and the output is never an earlier test's.
fn fresh(name: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let partial = path.with_file_name(format!(".{name}.partial"));
    for stale in [&path, &partial] {
        match std::fs::remove_file(stale) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("cannot clear {name}: {error}")),
        }
    }
    Ok(path)
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

const PNG_FLAGS: [&str; 4] = ["--kind", "image", "--output-format", "png"];

#[test]
fn host_3_a_pipe_in_and_a_pipe_out_disarms_and_decodes_to_the_same_pixels() -> TestResult {
    let mut args = vec!["disarm"];
    args.extend(PNG_FLAGS);
    let (status, stdout, stderr) = opencdr(&args, &grey_png(16, 12))?;
    if status != 0 {
        return Err(format!("status {status}: {stderr}"));
    }
    let decoded = oracle::decode(&stdout)?;
    if (decoded.width, decoded.height) != (16, 12) {
        return Err(format!(
            "the output is {}x{}",
            decoded.width, decoded.height
        ));
    }
    let pixels = decoded.frames.first().ok_or("no frame")?.pixels.clone();
    if pixels != rgb_of_grey(&grey_samples(16, 12)) {
        return Err("the piped output pixels differ from the input".to_owned());
    }
    Ok(())
}

#[test]
fn host_3_a_real_terminal_stdout_is_refused_and_its_error_is_coloured() -> TestResult {
    // script(1) runs the command on a pseudo-terminal, so stdout and stderr are real terminals here.
    let input = fresh("host_3_tty_input.png")?;
    std::fs::write(&input, grey_png(8, 8))
        .map_err(|error| format!("cannot write the input: {error}"))?;
    let command = format!(
        "{BIN} disarm {} --kind image --output-format png",
        text(&input)
    );
    let output = Command::new("script")
        .args(["-qec", command.as_str(), "/dev/null"])
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("script(1) is needed for this test: {error}"))?;
    let shown = String::from_utf8_lossy(&output.stdout).into_owned();
    if output.status.code() != Some(2)
        || !shown.contains("refusing to write image bytes to a terminal")
    {
        return Err(format!("status {:?}: {shown}", output.status.code()));
    }
    // The error tag is bold red: anstyle writes the bold and the red as two sequences, before the word `error`.
    if !shown.contains("\u{1b}[1m\u{1b}[31merror") {
        return Err("the error on a terminal carries no colour".to_owned());
    }
    Ok(())
}

#[test]
fn host_3_the_o_form_writes_the_same_bytes_as_the_pipe() -> TestResult {
    let input = grey_png(16, 12);
    let mut piped_args = vec!["disarm"];
    piped_args.extend(PNG_FLAGS);
    let (_, piped, _) = opencdr(&piped_args, &input)?;

    let out = fresh("host_3_o_form.png")?;
    let out_text = text(&out);
    let mut file_args = vec!["disarm", "-", "-o", out_text.as_str()];
    file_args.extend(PNG_FLAGS);
    let (status, stdout, stderr) = opencdr(&file_args, &input)?;
    if status != 0 || !stdout.is_empty() {
        return Err(format!(
            "status {status}, {} bytes on stdout: {stderr}",
            stdout.len()
        ));
    }
    let written =
        std::fs::read(&out).map_err(|error| format!("cannot read the output: {error}"))?;
    if written != piped {
        return Err("the file and the pipe hold different bytes".to_owned());
    }
    Ok(())
}

#[test]
fn host_2_the_quickstart_command_1_runs_verbatim_and_fits_a_4000x3000_photo_to_2048x1536()
-> TestResult {
    let upload = fresh("host_2_upload.bin")?;
    std::fs::write(&upload, grey_png(4000, 3000))
        .map_err(|error| format!("cannot write the input: {error}"))?;
    let clean = fresh("host_2_clean.png")?;
    // The quickstart's first command, verbatim: no output format is named (this build writes PNG by default, DX-1).
    let (status, _, stderr) = opencdr(
        &[
            "disarm",
            &text(&upload),
            "-o",
            &text(&clean),
            "--kind",
            "image",
            "--max-dimensions",
            "2048x2048",
        ],
        b"",
    )?;
    if status != 0 {
        return Err(format!("disarm exited {status}: {stderr}"));
    }
    if !stderr.contains("note[fitted]: a page was fitted to its box; written at 2048x1536") {
        return Err(format!("no fitted note: {stderr}"));
    }
    let decoded = oracle::decode(&std::fs::read(&clean).map_err(|error| error.to_string())?)?;
    if (decoded.width, decoded.height) != (2048, 1536) {
        return Err(format!(
            "the output is {}x{}",
            decoded.width, decoded.height
        ));
    }
    Ok(())
}

#[test]
fn host_2_the_quickstart_command_2_prints_the_budget_of_the_size() -> TestResult {
    let (status, stdout, _) = opencdr(&["budget", "image", "4000x3000"], b"")?;
    if status != 0 || !String::from_utf8_lossy(&stdout).starts_with("budget: image 4000x3000") {
        return Err(format!("budget exited {status}"));
    }
    Ok(())
}

#[test]
fn host_2_a_policy_file_disarms_the_same_bytes_as_the_flags() -> TestResult {
    let input = grey_png(16, 12);
    let mut flags = vec!["disarm"];
    flags.extend(PNG_FLAGS);
    flags.extend(["--max-dimensions", "32x32"]);
    let (flag_status, flag_bytes, _) = opencdr(&flags, &input)?;

    let file = fresh("host_2_policy.toml")?;
    std::fs::write(
        &file,
        "kind = \"image\"\noutput_format = \"png\"\nmax_dimensions = \"32x32\"\n",
    )
    .map_err(|error| format!("cannot write the policy: {error}"))?;
    let (file_status, file_bytes, stderr) = opencdr(&["disarm", "--policy", &text(&file)], &input)?;
    if flag_status != 0 || file_status != 0 {
        return Err(format!(
            "statuses {flag_status} and {file_status}: {stderr}"
        ));
    }
    if flag_bytes != file_bytes {
        return Err("the policy file and the flags wrote different bytes".to_owned());
    }
    Ok(())
}

#[test]
fn host_2_a_flag_overrides_the_policy_file() -> TestResult {
    let file = fresh("host_2_override.toml")?;
    std::fs::write(
        &file,
        "kind = \"image\"\noutput_format = \"png\"\nmax_dimensions = \"32x32\"\n",
    )
    .map_err(|error| format!("cannot write the policy: {error}"))?;
    let (status, stdout, stderr) = opencdr(
        &[
            "disarm",
            "--policy",
            &text(&file),
            "--max-dimensions",
            "4x4",
            "--oversize",
            "reject",
        ],
        &grey_png(16, 12),
    )?;
    if status != 3 || !stdout.is_empty() || !stderr.contains("error[dimensions-exceeded]") {
        return Err(format!("status {status}: {stderr}"));
    }
    Ok(())
}

#[test]
fn host_2_or_reports_the_alternative_that_matched() -> TestResult {
    let (status, _, stderr) = opencdr(
        &[
            "disarm",
            "--kind",
            "image",
            "--output-format",
            "png",
            "--max-dimensions",
            "4x4",
            "--oversize",
            "reject",
            "--name",
            "tiny",
            "--or",
            "--kind",
            "image",
            "--output-format",
            "png",
            "--name",
            "wide",
        ],
        &grey_png(16, 12),
    )?;
    if status != 0 || !stderr.contains("note[matched]: alternative 2 (wide)") {
        return Err(format!("status {status}: {stderr}"));
    }
    Ok(())
}

#[test]
fn host_2_a_file_of_alternatives_is_read_in_its_order() -> TestResult {
    let file = fresh("host_2_alternatives.toml")?;
    std::fs::write(
        &file,
        "[[alternative]]\nname = \"tiny\"\nkind = \"image\"\noutput_format = \"png\"\nmax_dimensions = \"4x4\"\noversize = \"reject\"\n\n[[alternative]]\nname = \"wide\"\nkind = \"image\"\noutput_format = \"png\"\n",
    )
    .map_err(|error| format!("cannot write the policy: {error}"))?;
    let (status, _, stderr) = opencdr(&["disarm", "--policy", &text(&file)], &grey_png(16, 12))?;
    if status != 0 || !stderr.contains("note[matched]: alternative 2 (wide)") {
        return Err(format!("status {status}: {stderr}"));
    }
    Ok(())
}

#[test]
fn host_2_a_policy_file_longer_than_its_cap_is_a_usage_error_before_anything_is_read() -> TestResult
{
    let file = fresh("host_2_too_large.toml")?;
    let mut text_body = String::from("kind = \"image\"\n");
    while text_body.len() <= 64 * 1024 {
        text_body.push_str("# padding that makes the file longer than its cap\n");
    }
    std::fs::write(&file, text_body)
        .map_err(|error| format!("cannot write the policy: {error}"))?;
    let (status, stdout, stderr) = opencdr(&["disarm", "--policy", &text(&file)], &grey_png(8, 8))?;
    if status != 2 || !stdout.is_empty() || !stderr.contains("larger than 65536 bytes") {
        return Err(format!("status {status}: {stderr}"));
    }
    Ok(())
}

#[test]
fn host_3_a_device_as_the_input_file_is_read_to_the_cap_and_refused_by_the_host() -> TestResult {
    // /dev/zero never ends: the read is capped at the policy's input limit, so the host refuses the input by its own cap.
    let (status, stdout, stderr) = opencdr(
        &[
            "disarm",
            "/dev/zero",
            "--kind",
            "image",
            "--output-format",
            "png",
            "--max-input-bytes",
            "1MiB",
        ],
        b"",
    )?;
    if status != 3 || !stdout.is_empty() || !stderr.contains("error[input-bytes-exceeded]") {
        return Err(format!("status {status}: {stderr}"));
    }
    Ok(())
}

#[test]
fn host_3_a_device_on_standard_input_is_read_to_the_cap_and_refused_by_the_host() -> TestResult {
    let zero =
        File::open("/dev/zero").map_err(|error| format!("cannot open /dev/zero: {error}"))?;
    let output = Command::new(BIN)
        .args([
            "disarm",
            "--kind",
            "image",
            "--output-format",
            "png",
            "--max-input-bytes",
            "1MiB",
        ])
        .stdin(Stdio::from(zero))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|error| format!("cannot run opencdr: {error}"))?;
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    if output.status.code() != Some(3) || !stderr.contains("error[input-bytes-exceeded]") {
        return Err(format!("status {:?}: {stderr}", output.status.code()));
    }
    Ok(())
}

#[test]
fn dx_2_a_quality_or_lossless_refusal_names_a_remedy_that_runs() -> TestResult {
    for setting in [["--quality", "85"], ["--lossless", "true"]] {
        let mut args = vec!["disarm", "--kind", "image"];
        args.extend(setting);
        let (status, stdout, stderr) = opencdr(&args, &grey_png(16, 12))?;
        let dropped = setting[0];
        let change = format!("change: --output-format png and drop {dropped}");
        if status != 3 || !stdout.is_empty() || !stderr.contains(&change) {
            return Err(format!("status {status}, no `{change}`: {stderr}"));
        }
        // The remedy the refusal names, run verbatim with the setting dropped: it succeeds.
        let (status, _, stderr) = opencdr(
            &["disarm", "--kind", "image", "--output-format", "png"],
            &grey_png(16, 12),
        )?;
        if status != 0 {
            return Err(format!(
                "the remedy for {dropped} exited {status}: {stderr}"
            ));
        }
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn host_3_an_output_that_is_a_symbolic_link_is_refused_and_its_target_is_untouched() -> TestResult {
    let target = fresh("host_3_link_target.png")?;
    std::fs::write(&target, b"untouched").map_err(|error| format!("cannot write: {error}"))?;
    let link = fresh("host_3_link.png")?;
    std::os::unix::fs::symlink(&target, &link).map_err(|error| format!("cannot link: {error}"))?;
    let (status, _, stderr) = opencdr(
        &[
            "disarm",
            "--kind",
            "image",
            "--output-format",
            "png",
            "-o",
            &text(&link),
        ],
        &grey_png(8, 8),
    )?;
    let kept = std::fs::read(&target).map_err(|error| error.to_string())?;
    if status != 2 || !stderr.contains("the output is a symbolic link") || kept != b"untouched" {
        return Err(format!("status {status}: {stderr}"));
    }
    Ok(())
}

#[test]
fn host_3_an_output_that_is_the_input_is_refused_before_the_input_is_read() -> TestResult {
    let input = fresh("host_3_same.png")?;
    let bytes = grey_png(8, 8);
    std::fs::write(&input, &bytes).map_err(|error| format!("cannot write: {error}"))?;
    let (status, _, stderr) = opencdr(
        &[
            "disarm",
            &text(&input),
            "--kind",
            "image",
            "--output-format",
            "png",
            "-o",
            &text(&input),
        ],
        b"",
    )?;
    if status != 2 || !stderr.contains("the output is the input file") {
        return Err(format!("status {status}: {stderr}"));
    }
    if std::fs::read(&input).map_err(|error| error.to_string())? != bytes {
        return Err("the input was changed".to_owned());
    }
    Ok(())
}

#[test]
fn host_3_an_existing_output_needs_force_and_force_replaces_it_leaving_no_partial_file()
-> TestResult {
    let out = fresh("host_3_existing.png")?;
    std::fs::write(&out, b"old").map_err(|error| format!("cannot write: {error}"))?;
    let args = [
        "disarm",
        "--kind",
        "image",
        "--output-format",
        "png",
        "-o",
        &text(&out),
    ];
    let (refused, _, stderr) = opencdr(&args, &grey_png(8, 8))?;
    if refused != 2 || !stderr.contains("pass --force") {
        return Err(format!("without --force: status {refused}: {stderr}"));
    }
    let mut forced = args.to_vec();
    forced.push("--force");
    let (status, _, stderr) = opencdr(&forced, &grey_png(8, 8))?;
    if status != 0 {
        return Err(format!("with --force: status {status}: {stderr}"));
    }
    let partial = out.with_file_name(".host_3_existing.png.partial");
    if partial.exists() {
        return Err("a partial file was left behind".to_owned());
    }
    if std::fs::read(&out)
        .map_err(|error| error.to_string())?
        .starts_with(b"old")
    {
        return Err("--force did not replace the file".to_owned());
    }
    Ok(())
}

#[test]
fn host_3_an_output_in_a_missing_directory_is_an_io_error_with_exit_1() -> TestResult {
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("no-such-dir")
        .join("out.png");
    let (status, stdout, stderr) = opencdr(
        &[
            "disarm",
            "--kind",
            "image",
            "--output-format",
            "png",
            "-o",
            &text(&out),
        ],
        &grey_png(8, 8),
    )?;
    if status != 1 || !stdout.is_empty() || !stderr.starts_with("error[io]:") {
        return Err(format!("status {status}: {stderr}"));
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn host_3_an_output_file_is_created_owner_only() -> TestResult {
    use std::os::unix::fs::PermissionsExt;
    let out = fresh("host_3_mode.png")?;
    let (status, _, stderr) = opencdr(
        &[
            "disarm",
            "--kind",
            "image",
            "--output-format",
            "png",
            "-o",
            &text(&out),
        ],
        &grey_png(8, 8),
    )?;
    if status != 0 {
        return Err(format!("status {status}: {stderr}"));
    }
    let mode = std::fs::metadata(&out)
        .map_err(|error| error.to_string())?
        .permissions()
        .mode()
        & 0o777;
    if mode != 0o600 {
        return Err(format!("the output mode is {mode:o}"));
    }
    Ok(())
}

#[test]
fn dx_1_the_documented_first_command_runs_verbatim_and_writes_a_png_with_its_default_note()
-> TestResult {
    let upload = fresh("dx_1_photo.png")?;
    std::fs::write(&upload, grey_png(16, 12))
        .map_err(|error| format!("cannot write the input: {error}"))?;
    let clean = fresh("dx_1_clean.png")?;
    // The first command of the documentation, verbatim: no output format is named, so the build's default applies.
    let (status, stdout, stderr) = opencdr(
        &[
            "disarm",
            &text(&upload),
            "-o",
            &text(&clean),
            "--kind",
            "image",
            "--max-dimensions",
            "500x500",
        ],
        b"",
    )?;
    if status != 0 || !stdout.is_empty() {
        return Err(format!("status {status}: {stderr}"));
    }
    let note = "note[output]: default output format: png (webp is not offered in this build)";
    if !stderr.lines().any(|line| line == note) {
        return Err(format!(
            "no default-output note on standard error: {stderr}"
        ));
    }
    let bytes = std::fs::read(&clean).map_err(|error| error.to_string())?;
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err("the output is not a PNG".to_owned());
    }
    let decoded = oracle::decode(&bytes)?;
    if (decoded.width, decoded.height) != (16, 12) {
        return Err(format!(
            "the output is {}x{}",
            decoded.width, decoded.height
        ));
    }
    let pixels = decoded.frames.first().ok_or("no frame")?.pixels.clone();
    if pixels != rgb_of_grey(&grey_samples(16, 12)) {
        return Err("the output pixels differ from the input".to_owned());
    }
    Ok(())
}

#[test]
fn dx_1_an_explicit_webp_output_is_refused_with_its_remedy_and_a_named_png_prints_no_default_note()
-> TestResult {
    let (status, stdout, stderr) = opencdr(
        &["disarm", "--kind", "image", "--output-format", "webp"],
        &grey_png(16, 12),
    )?;
    if status != 3
        || !stdout.is_empty()
        || !stderr.contains("error[output-not-available]")
        || !stderr.contains("--output-format png")
    {
        return Err(format!("status {status}: {stderr}"));
    }
    let (status, _, stderr) = opencdr(
        &["disarm", "--kind", "image", "--output-format", "png"],
        &grey_png(16, 12),
    )?;
    if status != 0 || stderr.contains("note[output]") {
        return Err(format!(
            "status {status}, a default note for a named output: {stderr}"
        ));
    }
    Ok(())
}

#[test]
fn host_3_a_missing_input_file_is_exit_1_naming_its_change_and_writes_nothing() -> TestResult {
    let input = fresh("host_3_missing_input.png")?;
    let output = fresh("host_3_missing_input.out.png")?;
    let (status, stdout, stderr) = opencdr(
        &[
            "disarm",
            &text(&input),
            "--kind",
            "image",
            "--output-format",
            "png",
            "-o",
            &text(&output),
        ],
        b"",
    )?;
    if status != 1
        || !stdout.is_empty()
        || !stderr.starts_with("error[io]: cannot read the input file\n")
        || !stderr.contains("change: pass an existing, readable file as INPUT")
        || output.exists()
        || stderr.contains(&text(&input))
    {
        return Err(format!("status {status}: {stderr}"));
    }
    // The twin: the same command over a file that exists disarms.
    std::fs::write(&input, grey_png(8, 8)).map_err(|error| format!("cannot write: {error}"))?;
    let (status, _, stderr) = opencdr(
        &[
            "disarm",
            &text(&input),
            "--kind",
            "image",
            "--output-format",
            "png",
            "-o",
            &text(&output),
        ],
        b"",
    )?;
    if status != 0 || !output.exists() {
        return Err(format!("the twin was status {status}: {stderr}"));
    }
    Ok(())
}

#[test]
fn host_3_a_missing_policy_file_is_exit_1_and_a_policy_that_is_not_text_stays_a_usage_error()
-> TestResult {
    let policy = fresh("host_3_missing_policy.toml")?;
    let (status, stdout, stderr) =
        opencdr(&["disarm", "--policy", &text(&policy)], &grey_png(8, 8))?;
    if status != 1
        || !stdout.is_empty()
        || !stderr.starts_with("error[io]: cannot read the policy file\n")
        || !stderr.contains("change: pass an existing, readable file to --policy FILE")
    {
        return Err(format!("status {status}: {stderr}"));
    }
    std::fs::write(&policy, [0xff_u8, 0xfe, 0x00])
        .map_err(|error| format!("cannot write: {error}"))?;
    let (status, _, stderr) = opencdr(&["disarm", "--policy", &text(&policy)], &grey_png(8, 8))?;
    if status != 2 || !stderr.starts_with("error[usage]: the policy file is not UTF-8 text") {
        return Err(format!("status {status}: {stderr}"));
    }
    Ok(())
}
