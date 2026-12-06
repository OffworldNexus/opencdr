use image_webp::{ColorType, EncoderParams, WebPEncoder};
use std::io::Cursor;

fn main() {
    let q: u8 = std::env::args().nth(1).map_or(101, |s| s.parse().unwrap());
    let data = vec![128u8; 16 * 16 * 3]; // 16 x 16 RGB8
    let mut p = EncoderParams::default();
    p.use_lossy = true;
    p.lossy_quality = q; // documented range 0..=100; 101..=255 panics at encoder.rs:755
    let mut out = Vec::new();
    let mut enc = WebPEncoder::new(Cursor::new(&mut out));
    enc.set_params(p);
    let r = enc.encode(&data, 16, 16, ColorType::Rgb8);
    println!("q={q} result={:?} bytes={}", r, out.len());
}
