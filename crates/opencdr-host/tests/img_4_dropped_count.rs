//! IMG-4 and COL-6 through the real decoder, verifier and encoder (ADR-0001 decision 3): the honest decoder's count of
//! the metadata fields it read and dropped reaches `Disarmed.metadata_dropped`, and the verifier accepts the stream that
//! carries the rest. The hostile path (a count that lies about the mask or the mode) is proved by the table test
//! `wall_1_hostile_decoder`, scenarios 72 and 73. The real PNG encoder cannot write metadata yet, so the count is read
//! through the echo encoder (`common::png::png_host_echo`), and the real encoder's refusal of such a document is pinned
//! by its own test.

mod common;

use common::TestResult;
use common::png::{png_host, png_host_echo};
use opencdr_policy::{Code, Kind, MetaGroup, MetadataMode};
use opencdr_testkit::exif::{ascii, exif_block, tiff};

/// A 4 × 3 gray PNG whose `eXIf` block carries `ifd0`.
fn png(ifd0: Vec<opencdr_testkit::exif::Field>) -> Vec<u8> {
    let block = exif_block(&tiff(ifd0, None, None));
    opencdr_testkit::pngs::build(
        (4, 3),
        (0, 8),
        false,
        &(0..12).collect::<Vec<u8>>(),
        &[opencdr_testkit::pngs::chunk(b"eXIf", &block)],
    )
}

/// The policy that keeps the Author and Camera groups, with PNG output.
fn keep_policy() -> Result<opencdr_policy::Policy, String> {
    common::builder(Kind::Image)
        .output_format(opencdr_policy::Format::Png)
        .metadata(MetadataMode::Keep)
        .metadata_groups([MetaGroup::Author, MetaGroup::Camera])
        .build()
        .map_err(|error| format!("{error:?}"))
}

#[test]
fn img_4_the_disarmed_result_reports_the_fields_the_real_decoder_dropped() -> TestResult {
    let host = png_host_echo()?;
    let input = png(vec![
        ascii(0x013B, "A\u{202E}lice".as_bytes()),
        ascii(0x0110, "Café".as_bytes()),
    ]);
    let disarmed = host
        .disarm(&input, &keep_policy()?)
        .map_err(|rejected| format!("the honest document is refused: {:?}", rejected.code()))?;
    if disarmed.metadata_dropped != 1 {
        return Err(format!(
            "the result drops {}, expected the one bidi-override Artist",
            disarmed.metadata_dropped
        ));
    }
    Ok(())
}

#[test]
fn img_4_the_real_png_encoder_refuses_a_keep_document_with_metadata_as_documented() -> TestResult {
    // The real PNG encoder writes no metadata yet: a document that emits a field (here the Camera group's Model, which is
    // kept) is refused after its header, as `output-not-available` for the output (the encoder's status). A document whose
    // fields are all dropped carries no emitted metadata and is released (the test above reads that count).
    let host = png_host()?;
    let input = png(vec![ascii(0x0110, "Café".as_bytes())]);
    match host.disarm(&input, &keep_policy()?) {
        Err(rejected)
            if rejected.code() == Code::OutputNotAvailable
                && rejected.key() == Some("output_format") =>
        {
            Ok(())
        }
        Err(rejected) => Err(format!(
            "refused otherwise: {:?} {:?}",
            rejected.code(),
            rejected.key()
        )),
        Ok(disarmed) => Err(format!(
            "released as PNG (drops {})",
            disarmed.metadata_dropped
        )),
    }
}

#[test]
fn img_4_a_document_with_nothing_read_reports_zero_under_metadata_none() -> TestResult {
    let host = png_host()?;
    // Under mode `none` the block is never parsed: the same bidi-override Artist is neither read nor counted.
    let input = png(vec![ascii(0x013B, "A\u{202E}lice".as_bytes())]);
    let policy = common::builder(Kind::Image)
        .output_format(opencdr_policy::Format::Png)
        .build()
        .map_err(|error| format!("{error:?}"))?;
    match host.disarm(&input, &policy) {
        Ok(disarmed) if disarmed.metadata_dropped == 0 => Ok(()),
        Ok(disarmed) => Err(format!(
            "mode none reports {} dropped",
            disarmed.metadata_dropped
        )),
        Err(rejected) => Err(format!(
            "mode none refuses the document: {:?}",
            rejected.code()
        )),
    }
}
