//! How faithful a lossy WebP is to its source (IMG-1), shared by every test that reads one: the PSNR of a plane, the alpha
//! check of a lossy still, and the translucent fixture that makes that check meaningful. Dev and test only.

use crate::webp::Decoded;

/// The PSNR floor, in dB, of a lossy plane (the colour planes of a smooth picture, and the alpha plane): the floor a broken
/// encoder (a wrong colour, a shifted row, a dropped plane) falls under.
pub const ALPHA_PSNR_FLOOR_DB: f64 = 30.0;

/// The first pixel of an RGBA picture made translucent (alpha 128), so every RGBA fixture carries an alpha below 255 that
/// the encoder must keep. A picture of `channels` other than 4 passes through unchanged.
#[must_use]
pub fn translucent_first_pixel(channels: usize, mut samples: Vec<u8>) -> Vec<u8> {
    if channels == 4
        && let Some(alpha) = samples.get_mut(3)
    {
        *alpha = 128;
    }
    samples
}

/// The PSNR in dB of `decoded` against `source`, two 8-bit sample buffers of equal, non-zero length.
///
/// # Errors
///
/// A message when the lengths differ or are zero.
pub fn psnr_db(source: &[u8], decoded: &[u8]) -> Result<f64, String> {
    if source.len() != decoded.len() || source.is_empty() {
        return Err(format!(
            "{} decoded samples against {} source samples",
            decoded.len(),
            source.len()
        ));
    }
    let squares: f64 = source
        .iter()
        .zip(decoded)
        .map(|(a, b)| {
            let d = f64::from(*a) - f64::from(*b);
            d * d
        })
        .sum();
    let mse = squares / source.len() as f64;
    Ok(if mse <= 0.0 {
        f64::INFINITY
    } else {
        10.0 * (255.0 * 255.0 / mse).log10()
    })
}

/// The alpha plane of a packed RGBA picture: every fourth byte.
fn alpha_plane(samples: &[u8]) -> Vec<u8> {
    samples.iter().skip(3).step_by(4).copied().collect()
}

/// IMG-1 (lossy alpha) for one still of `channels` per pixel: a source with an alpha below 255 comes out with its alpha, so
/// the decoded channels are the source's, and its alpha plane keeps [`ALPHA_PSNR_FLOOR_DB`] against the source. An opaque
/// RGBA source may come out as RGB.
///
/// # Errors
///
/// A message naming `what` when the alpha is dropped, the fixture is opaque (so it tests nothing), or the alpha plane falls
/// under the floor.
pub fn check_lossy_alpha(
    what: &str,
    channels: usize,
    source: &[u8],
    decoded: &Decoded,
) -> Result<(), String> {
    let source_alpha = if channels == 4 {
        alpha_plane(source)
    } else {
        Vec::new()
    };
    let opaque = channels == 4 && source_alpha.iter().all(|alpha| *alpha == 255);
    if decoded.channels != channels && !(opaque && decoded.channels == 3) {
        return Err(format!(
            "{what}: decoded {} channels, the source has {channels} and alpha below 255 is dropped",
            decoded.channels
        ));
    }
    if channels == 4 {
        if opaque {
            return Err(format!(
                "{what}: the fixture's alpha is opaque, so it tests no alpha"
            ));
        }
        let db = psnr_db(&source_alpha, &alpha_plane(&decoded.samples))?;
        if db < ALPHA_PSNR_FLOOR_DB {
            return Err(format!(
                "{what}: the alpha plane is {db:.1} dB, floor {ALPHA_PSNR_FLOOR_DB}"
            ));
        }
    }
    Ok(())
}
