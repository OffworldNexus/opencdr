//! Usage: odd_edge [--write <dir>]
//! Encodes each size and pattern with webp-lossy 0.2.0, decodes with image-webp's decoder and prints
//! the max per-channel error of the interior, the last column, the last row and the corner.
//! With --write, also writes <dir>/<pattern>-<rgb|rgba>-<w>x<h>.webp for libwebp_edge.py.
use webp_lossy_odd_size_probes::{decode, edge_report, encode, Pattern};

const SIZES: [(usize, usize); 14] = [
    (16383, 1), // the trust note's widest probe: height 1 is odd
    (1, 16383),
    (16, 16), // control: even, macroblock-aligned
    (17, 17),
    (16, 17),
    (17, 16),
    (1, 2),
    (2, 1),
    (1, 1),
    (3, 5),
    (33, 17),
    (31, 31),
    (15, 15),
    (18, 18), // control: even, not macroblock-aligned
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = match args.as_slice() {
        [flag, d] if flag == "--write" => Some(d.clone()),
        [] => None,
        _ => {
            eprintln!("usage: odd_edge [--write <dir>]");
            std::process::exit(2);
        }
    };
    for p in Pattern::ALL {
        for rgba in [false, true] {
            if p.has_alpha() && !rgba {
                continue;
            }
            for (w, h) in SIZES {
                let tag = format!("{}-{}-{w}x{h}", p.name(), if rgba { "rgba" } else { "rgb" });
                let out = match encode(p, w, h, rgba, 75.0) {
                    Ok(o) => o,
                    Err(e) => {
                        println!("{tag}\tencode-error {e}");
                        continue;
                    }
                };
                if let Some(d) = &dir {
                    std::fs::write(format!("{d}/{tag}.webp"), &out).expect("write webp");
                }
                match decode(&out) {
                    Ok((dw, dh, ch, buf)) => {
                        let r = edge_report(p, dw, dh, ch, &buf);
                        println!(
                            "{tag}\tbytes={}\tdecoded={dw}x{dh}x{ch}\tinterior={}\tlast_col={}\tlast_row={}\tcorner={}",
                            out.len(),
                            r.max_err_interior,
                            r.max_err_last_col,
                            r.max_err_last_row,
                            r.max_err_corner
                        );
                    }
                    Err(e) => println!("{tag}\tbytes={}\tdecode-error {e}", out.len()),
                }
            }
        }
    }
}
