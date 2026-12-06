use image_webp::{ColorType, EncoderParams, WebPDecoder, WebPEncoder};
use std::io::Cursor;

fn main() {
    let w: u32 = std::env::args()
        .nth(1)
        .map_or(16384, |s| s.parse().unwrap());
    let data = vec![128u8; w as usize * 4]; // W x 1, RGBA8
    let mut p = EncoderParams::default();
    p.use_lossy = true;
    p.lossy_quality = 75;
    let mut out = Vec::new();
    let mut enc = WebPEncoder::new(Cursor::new(&mut out));
    enc.set_params(p);
    let r = enc.encode(&data, w, 1, ColorType::Rgba8); // Ok(()) at 16384; Err(InvalidDimensions) at 16385
    println!("W={w} RGBA encode={r:?} bytes={}", out.len());
    let Ok(mut dec) = WebPDecoder::new(Cursor::new(out.as_slice())) else {
        return;
    };
    let mut buf = vec![0u8; dec.output_buffer_size().unwrap()];
    println!(
        "dimensions={:?} read_image={:?}",
        dec.dimensions(),
        dec.read_image(&mut buf)
    );
}
