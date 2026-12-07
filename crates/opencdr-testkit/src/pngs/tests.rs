//! The real-inflater checks of the PNG writers: the fixed-literal stream and the level-6 deflate stream are inflated by
//! `miniz_oxide`, an independent inflater, and must give back their input.

use super::{
    adam7_filtered, assemble, ihdr_body, scanlines_filtered, zlib_deflate, zlib_fixed_literals,
    zlib_stored,
};
use crate::png;

/// Decodes a PNG with the `png` crate, the independent decoder, and returns its pixels.
fn decode(file: &[u8]) -> Result<Vec<u8>, String> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(file))
        .read_info()
        .map_err(|error| format!("the png crate refuses the file: {error}"))?;
    let size = reader
        .output_buffer_size()
        .ok_or("the png crate reports no output size")?;
    let mut out = vec![0_u8; size];
    reader
        .next_frame(&mut out)
        .map_err(|error| format!("the png crate cannot read the frame: {error}"))?;
    Ok(out)
}

/// Seeded xorshift bytes: a picture that every filter has something to predict from.
fn picture(len: usize, seed: u64) -> Vec<u8> {
    let mut state = seed | 1;
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 24) as u8
        })
        .collect()
}

/// Every PNG filter type (0 none, 1 sub, 2 up, 3 average, 4 paeth), and the cycling mix of them, decodes with the
/// `png` crate to the pixels it was filtered from: straight and Adam7, at rgba8, gray8 and rgb16, on an odd size so
/// the passes have ragged edges.
#[test]
fn every_filter_type_decodes_to_its_pixels() -> Result<(), String> {
    let (w, h) = (37_usize, 23_usize);
    for (colour, depth, bpp) in [(6_u8, 8_u8, 4_usize), (0, 8, 1), (2, 16, 6)] {
        let pixels = picture(w * h * bpp, u64::from(colour) + 11);
        for interlaced in [false, true] {
            for kind in [0_u8, 1, 2, 3, 4, 5] {
                let kind_of = move |row: usize| {
                    if kind == 5 { (row % 5) as u8 } else { kind }
                };
                let data = if interlaced {
                    adam7_filtered(&pixels, w, h, bpp, kind_of)
                } else {
                    scanlines_filtered(&pixels, w * bpp, bpp, kind_of)
                };
                let ihdr = ihdr_body(w as u32, h as u32, depth, colour, u8::from(interlaced));
                let file = assemble(&ihdr, &zlib_stored(&data));
                if decode(&file)? != pixels {
                    return Err(format!(
                        "filter {kind}, colour {colour}, interlaced {interlaced}: the png crate decodes other pixels"
                    ));
                }
            }
        }
    }
    Ok(())
}

/// Every byte value, then a pseudo-random run: the literal stream inflates to its input, and its length is exactly the
/// one an all-literal block has, so no match slipped in.
#[test]
fn fixed_literals_inflate_to_their_input_and_hold_no_match() -> Result<(), String> {
    let mut data: Vec<u8> = (0..=255).collect();
    let mut state = 0x1234_5678_9ABC_DEF0_u64;
    for _ in 0..4096 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        data.push((state >> 24) as u8);
    }
    let stream = zlib_fixed_literals(&data);
    let back = miniz_oxide::inflate::decompress_to_vec_zlib(&stream)
        .map_err(|error| format!("the literal stream does not inflate: {error:?}"))?;
    if back != data {
        return Err("the literal stream inflates to other bytes".to_owned());
    }
    let block_bits: usize = 3
        + 7
        + data
            .iter()
            .map(|&byte| if byte < 144 { 8 } else { 9 })
            .sum::<usize>();
    if stream.len() != 2 + block_bits.div_ceil(8) + 4 {
        return Err("the stream is not the length of an all-literal block".to_owned());
    }
    Ok(())
}

/// The deflate stream of the level-6 writer inflates to its input.
#[test]
fn deflate_round_trips() -> Result<(), String> {
    let data: Vec<u8> = (0..20_000_u32).map(|i| (i % 251) as u8).collect();
    let back = miniz_oxide::inflate::decompress_to_vec_zlib(&zlib_deflate(&data))
        .map_err(|error| format!("{error:?}"))?;
    if back == data {
        Ok(())
    } else {
        Err("the deflate stream inflates to other bytes".to_owned())
    }
}
