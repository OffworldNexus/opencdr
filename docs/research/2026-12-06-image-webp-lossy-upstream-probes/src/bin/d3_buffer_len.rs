use image_webp::{ColorType, EncoderParams, WebPEncoder};
use std::io::Cursor;

fn main() {
    let mut a = std::env::args().skip(1);
    let lossy = a.next().as_deref() == Some("lossy");
    let n: usize = a.next().map_or(47, |s| s.parse().unwrap());
    let data = vec![128u8; n]; // a 4 x 4 RGB8 image needs 48 bytes
    let mut p = EncoderParams::default();
    p.use_lossy = lossy; // false = lossless (mod.rs:167), true = lossy (encoder.rs:631)
    p.lossy_quality = 75; // explicit: the lossy line is quality 75
    let mut out = Vec::new();
    let mut enc = WebPEncoder::new(Cursor::new(&mut out));
    enc.set_params(p);
    let r = enc.encode(&data, 4, 4, ColorType::Rgb8);
    println!("lossy={lossy} n={n} result={:?}", r.map(|_| out.len()));
}
