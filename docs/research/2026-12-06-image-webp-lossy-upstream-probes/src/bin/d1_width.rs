use image_webp::{ColorType, EncoderParams, WebPDecoder, WebPEncoder};
use std::io::Cursor;

fn main() {
    let w: u32 = std::env::args()
        .nth(1)
        .map_or(16385, |s| s.parse().unwrap());
    let data = vec![128u8; w as usize * 3]; // W x 1, RGB8
    let mut p = EncoderParams::default();
    p.use_lossy = true;
    p.lossy_quality = 75;
    let mut out = Vec::new();
    let mut enc = WebPEncoder::new(Cursor::new(&mut out));
    enc.set_params(p);
    let r = enc.encode(&data, w, 1, ColorType::Rgb8); // Ok(()) for every W
    let field = u16::from_le_bytes([out[26], out[27]]) & 0x3fff; // VP8 width field
    println!("W={w} encode={r:?} vp8_width_field={field}");
    let d = WebPDecoder::new(Cursor::new(out.as_slice())).map(|d| d.dimensions());
    println!("decoded={d:?}");
}
