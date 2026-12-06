//! The PNG host of the image tests: the real identify, verifier and PNG encoder, with a PNG decoder given by the test (the
//! real PNG decoder, or the hostile module), loaded into one host; and a PNG written by the independent `png` crate.

use opencdr_guest_png::{DECODER_PIN, ENCODER_PIN};
use opencdr_host::{EncoderInfo, Host, HostConfig, ModulePin, ModulePins, ModuleSource};
use opencdr_policy::Format;

use super::{identify_bytes, import_fuel, verifier_bytes};

/// The identity of a module for the pin table: the encoder's and the decoder's own pins, or the fixture's.
fn identity(module: &ModuleSource, decoder: (&str, &str), encoder: (&str, &str)) -> EncoderInfo {
    let (name, version) = match module {
        ModuleSource::Encoder(..) => encoder,
        ModuleSource::Decoder(..) => decoder,
        _ => ("test-module", "0.0.0"),
    };
    EncoderInfo {
        name: name.to_owned(),
        version: version.to_owned(),
    }
}

/// A host of the real identify and verifier with `decoder` and `encoder` as the PNG modules, each pinned under its
/// identity.
fn host_of_png(
    decoder: Vec<u8>,
    decoder_pin: (&str, &str),
    encoder: Vec<u8>,
    encoder_pin: (&str, &str),
) -> Result<Host, String> {
    let modules = vec![
        ModuleSource::Identify(identify_bytes()?),
        ModuleSource::Verifier(verifier_bytes()?),
        ModuleSource::Decoder(Format::Png, decoder),
        ModuleSource::Encoder(Format::Png, encoder),
    ];
    let pins = modules
        .iter()
        .map(|module| ModulePin::for_module(module, 1, identity(module, decoder_pin, encoder_pin)))
        .collect();
    Host::new(HostConfig {
        modules,
        pins: ModulePins::new(pins),
        import_fuel: import_fuel(),
    })
    .map_err(|e| e.to_string())
}

/// The host with the real identify, verifier and PNG encoder, and `decoder` as the PNG decoder pinned as `pin`.
///
/// # Errors
///
/// A message when the host refuses a module.
pub fn host_with_decoder(decoder: Vec<u8>, pin: (&str, &str)) -> Result<Host, String> {
    let encoder = opencdr_testkit::guest_bytes(opencdr_testkit::Guest::PngEncoder)?;
    host_of_png(decoder, pin, encoder, ENCODER_PIN)
}

/// The host of the metadata verifier tests: the real identify, verifier and PNG decoder, and the echo encoder (the
/// recording WAT encoder of the attempt tests) as the PNG output. The real PNG encoder cannot write metadata yet, so it
/// refuses a document with a Meta frame before the verifier's verdict on that frame is reached; the echo encoder reads
/// the verified stream and writes it back, so each verdict the verifier gives is the one the row asserts.
///
/// # Errors
///
/// A message when a module cannot be built or the host refuses it.
pub fn png_host_echo() -> Result<Host, String> {
    let echo = opencdr_host::testkit::wat(&opencdr_host::testkit::echo_encoder())?;
    let decoder = opencdr_testkit::guest_bytes(opencdr_testkit::Guest::PngDecoder)?;
    let encoder_pin = (
        opencdr_host::testkit::TEST_ENCODER_NAME,
        opencdr_host::testkit::TEST_ENCODER_VERSION,
    );
    host_of_png(decoder, DECODER_PIN, echo, encoder_pin)
}

/// The metadata host with the hostile decoder in the PNG decoder's place and the echo encoder as the PNG output.
///
/// # Errors
///
/// A message when a module cannot be built or the host refuses it.
pub fn hostile_host_echo() -> Result<Host, String> {
    let echo = opencdr_host::testkit::wat(&opencdr_host::testkit::echo_encoder())?;
    let decoder = opencdr_testkit::guest_bytes(opencdr_testkit::Guest::Hostile)?;
    let encoder_pin = (
        opencdr_host::testkit::TEST_ENCODER_NAME,
        opencdr_host::testkit::TEST_ENCODER_VERSION,
    );
    host_of_png(decoder, opencdr_hostile::PIN, echo, encoder_pin)
}

/// The host with the real PNG decoder (built for wasm32 with the decoder's own features), pinned as `DECODER_PIN`.
///
/// # Errors
///
/// A message when a module cannot be built or the host refuses it.
pub fn png_host() -> Result<Host, String> {
    let decoder = opencdr_testkit::guest_bytes(opencdr_testkit::Guest::PngDecoder)?;
    host_with_decoder(decoder, DECODER_PIN)
}

/// The host with the hostile decoder module in the PNG decoder's place, pinned as the hostile module names itself.
///
/// # Errors
///
/// A message when a module cannot be built or the host refuses it.
pub fn hostile_host() -> Result<Host, String> {
    let decoder = opencdr_testkit::guest_bytes(opencdr_testkit::Guest::Hostile)?;
    host_with_decoder(decoder, opencdr_hostile::PIN)
}

/// The input a scenario of the hostile module is fed: the PNG signature, the scenario byte, and a few padding bytes so
/// the identify guest and the decoder have a whole prefix to read.
#[must_use]
pub fn hostile_input(scenario: u8) -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, scenario];
    bytes.resize(32, 0);
    bytes
}

/// An eight-bit gray PNG of `width × height` samples, written with the independent `png` crate.
///
/// # Errors
///
/// A message when the `png` crate refuses to write the image.
pub fn gray_png(width: u32, height: u32, samples: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut encoder = opencdr_testkit::png::Encoder::new(&mut out, width, height);
    encoder.set_color(opencdr_testkit::png::ColorType::Grayscale);
    encoder.set_depth(opencdr_testkit::png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer
        .write_image_data(samples)
        .map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(out)
}
