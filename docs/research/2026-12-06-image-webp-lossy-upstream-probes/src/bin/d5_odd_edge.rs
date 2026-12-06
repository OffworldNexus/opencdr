use image_webp::{ColorType, EncoderParams, WebPDecoder, WebPEncoder};
use std::io::Cursor;

fn main() {
    let mut a = std::env::args()
        .skip(1)
        .map(|s| s.parse::<usize>().unwrap());
    let (w, h) = (a.next().unwrap_or(17), a.next().unwrap_or(17));
    let data: Vec<u8> = (0..w * h).flat_map(|_| [255u8, 0, 0]).collect(); // solid red
    let mut p = EncoderParams::default();
    p.use_lossy = true;
    p.lossy_quality = 75;
    let mut out = Vec::new();
    let mut enc = WebPEncoder::new(Cursor::new(&mut out));
    enc.set_params(p);
    enc.encode(&data, w as u32, h as u32, ColorType::Rgb8)
        .unwrap(); // Ok
    let mut dec = WebPDecoder::new(Cursor::new(out.as_slice())).unwrap();
    let mut buf = vec![0u8; dec.output_buffer_size().unwrap()];
    dec.read_image(&mut buf).unwrap();
    let px = |x: usize, y: usize| buf[(y * w + x) * 3..][..3].to_vec();
    println!(
        "{w}x{h} (0,0)={:?} (w-1,0)={:?} (0,h-1)={:?} (w-1,h-1)={:?}",
        px(0, 0),
        px(w - 1, 0),
        px(0, h - 1),
        px(w - 1, h - 1)
    );
}
