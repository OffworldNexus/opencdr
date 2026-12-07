//! The JPEG decoder (docs/design/images-ir.md section 4.3, ADR-0001 decision 3, ADR-0002 decision 7): one JPEG in, one
//! verified IR stream out, through libjpeg-turbo. Slice 2a, this module, opens the input through the C shim and reads
//! the file's header. Slice 2b writes the IR: the scan, the fit, the rows and the EXIF. Until then a readable header ends
//! as `internal-error`.
//!
//! The request, the errors and the heap arithmetic compile natively, so the workspace's tests run them. The codec and its
//! FFI are wasm32 code: the libjpeg archive is linked only into the module, and the host tests load that module.

#[cfg(target_arch = "wasm32")]
pub mod codec;
mod error;
#[cfg(target_arch = "wasm32")]
mod ffi;
#[cfg(any(test, target_arch = "wasm32"))]
mod heap;
mod request;

pub use error::DecodeError;
pub use request::Request;

#[cfg(target_arch = "wasm32")]
use codec::Codec;

/// Decodes the JPEG that `read` serves. Slice 2a opens the codec and reads the header, then stops: the only success in
/// 2b is a verified IR stream, and 2a writes none.
///
/// # Errors
///
/// The [`DecodeError`] of the first refusal: an unsupported precision (`Unsupported`), a file with no image (`Malformed`),
/// or, for a readable header, `Internal`, which is the 2a placeholder.
#[cfg(target_arch = "wasm32")]
pub fn decode<R>(request: &Request, read: R) -> Result<(), DecodeError>
where
    R: FnMut(u64, &mut [u8]) -> i64,
{
    let mut read = read;
    let mut codec = Codec::open(&mut read, request.input_len)?;
    let _header = codec.read_header()?;
    // Slice 2b writes the IR here: the scan, the fit, the rows and the EXIF. Until then a readable header ends the decode.
    Err(DecodeError::Internal)
}
