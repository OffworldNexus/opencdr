//! IMG-1 end to end, and WALL-1 through the real host (ADR-0001 decisions 2 to 5, ADR-0002 decision 3): a PNG in, a PNG
//! out. The PNG decoder, the verifier, the PNG encoder and the identify guest are the real modules, built for wasm32
//! and loaded through `Host::disarm`; the output is decoded by an independent reader and compared with the source
//! pixels. A truncated input is refused by the real decoder with a typed rejection.

mod common;

use common::png::{gray_png, png_host};
use common::{TestResult, ensure_policy};
use opencdr_policy::{Code, Kind};

#[test]
fn img_1_a_png_in_a_png_out_through_the_real_decoder_verifier_and_encoder() -> TestResult {
    let (width, height) = (37_u32, 23_u32);
    let samples: Vec<u8> = (0..width * height)
        .map(|i| u8::try_from((i * 29 + 7) % 256).unwrap_or(0))
        .collect();
    let input = gray_png(width, height, &samples)?;
    let host = png_host()?;
    let policy = ensure_policy(Kind::Image)?;

    let disarmed = host
        .disarm(&input, &policy)
        .map_err(|rejected| format!("the run was rejected: {rejected:?}"))?;

    if disarmed.encoder.name != opencdr_guest_png::ENCODER_PIN.0 {
        return Err(format!("the encoder is named {:?}", disarmed.encoder.name));
    }
    if disarmed.fitted || disarmed.background_applied {
        return Err("a page inside its box is neither fitted nor composited".to_owned());
    }
    let decoded = opencdr_testkit::oracle::decode(&disarmed.bytes)?;
    if (decoded.width, decoded.height) != (width, height) {
        return Err(format!(
            "the output is {}x{}",
            decoded.width, decoded.height
        ));
    }
    let pixels = decoded.frames.first().ok_or("no frame")?.pixels.clone();
    if pixels != samples {
        return Err("the output pixels differ from the source pixels".to_owned());
    }
    Ok(())
}

#[test]
fn wall_1_a_truncated_png_is_refused_by_the_real_decoder_with_a_typed_rejection() -> TestResult {
    let (width, height) = (37_u32, 23_u32);
    let samples = vec![9_u8; (width * height) as usize];
    let mut input = gray_png(width, height, &samples)?;
    input.truncate(input.len() / 2);
    let host = png_host()?;
    let policy = ensure_policy(Kind::Image)?;
    match host.disarm(&input, &policy) {
        Ok(_) => Err("a truncated PNG was disarmed".to_owned()),
        Err(rejected) => {
            if rejected.code() == Code::MalformedInput {
                Ok(())
            } else {
                Err(format!("the rejection is {:?}", rejected.code()))
            }
        }
    }
}
