//! WALL-2 (guests have no powers) on the JPEG decoder (#28). The module `scripts/wasm.sh` links against the libjpeg-turbo
//! archive (`make c-guest`) loads through the real host's load check, next to the real identify and verifier; its imports
//! are the decoder ABI's and no others. A readable header reaches libjpeg's header parser, which is the only evidence this
//! slice gives that the C path runs: slice 2b replaces that check with the IR. The tests read the module and never build it;
//! a missing file names the command that builds it.

mod common;

use common::jpeg::{document, gradient, jpeg_decoder_host, native_jpeg};
use common::{TestResult, builder};
use opencdr_host::Role;
use opencdr_ir::{EncoderOptions, Layout};
use opencdr_policy::{Code, Format, Kind};
use opencdr_testkit::ir_gen;

#[test]
fn wall_2_the_jpeg_decoder_module_passes_the_load_check() -> TestResult {
    let host = jpeg_decoder_host()?;
    if host.decoder_formats() != [Format::Jpeg] {
        return Err("the JPEG decoder was not loaded".to_owned());
    }
    if !host
        .load_report()
        .iter()
        .any(|entry| entry.role == Role::Decoder)
    {
        return Err("the load report has no decoder entry".to_owned());
    }
    Ok(())
}

#[test]
fn wall_2_a_readable_jpeg_header_shows_the_c_path_ran_until_slice_2b_replaces_it() -> TestResult {
    // Only this proves that libjpeg read a header: the decoder's answer is internal-error on purpose, because slice 2a writes
    // no IR. Slice 2b replaces this test with the decoder's real output.
    let samples = gradient(Layout::Rgb8, 16, 16);
    let stream = ir_gen::stream(&document(Layout::Rgb8, 16, 16, samples))?;
    let jpeg = native_jpeg(&stream, 80, EncoderOptions::new(false, false))?;
    let host = jpeg_decoder_host()?;
    let policy = builder(Kind::Image)
        .build()
        .map_err(|err| format!("the policy does not build: {err:?}"))?;
    match host.disarm(&jpeg, &policy) {
        Err(rejected) if rejected.code() == Code::InternalError => Ok(()),
        Err(rejected) => Err(format!(
            "a readable JPEG header ends as {:?}, not the slice 2a internal-error placeholder: {rejected:?}",
            rejected.code()
        )),
        Ok(_) => Err("the slice 2a decoder wrote an output".to_owned()),
    }
}
