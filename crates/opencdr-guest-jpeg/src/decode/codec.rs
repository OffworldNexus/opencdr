//! A safe handle on one libjpeg decompression: open it on a reader, read the file's header, and close it on drop. The C
//! calls, the raw pointers and the reader slot's lifetime stay in `ffi` (the one `unsafe` carve-out); this module is safe.

use super::error::DecodeError;
use super::ffi::{Handle, SlotOwner};

/// The reader the shim pulls the input through: the `read` import's shape, `(offset, buffer) -> count`.
pub type Reader<'a> = dyn FnMut(u64, &mut [u8]) -> i64 + 'a;

/// What the file's header declares, as libjpeg reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    /// The image width in pixels, as the file declares it.
    pub width: u32,
    /// The image height in pixels, as the file declares it.
    pub height: u32,
    /// The number of components of the file (1 grey, 3 YCbCr or RGB, 4 CMYK).
    pub components: u32,
    /// libjpeg's colour space of the file (`J_COLOR_SPACE`), before any output conversion.
    pub jpeg_color_space: i32,
    /// `true` for a progressive file (SOF2, SOF6 and SOF10).
    pub progressive: bool,
    /// `true` for an arithmetic-coded file (SOF9 to SOF11).
    pub arithmetic: bool,
}

/// One open libjpeg decompression that reads its input through a reader the codec owns. Fields drop in declaration order:
/// the handle closes the shim's state before the owner frees the reader slot the shim pointed at.
pub struct Codec<'a> {
    handle: Handle,
    _slot: SlotOwner<'a>,
}

impl<'a> Codec<'a> {
    /// Opens a decompression that reads its `input_len` bytes through `read`.
    ///
    /// # Errors
    ///
    /// [`DecodeError::Internal`] when the length does not fit the shim's signed type, or the shim cannot allocate its state.
    pub fn open(read: &'a mut Reader<'a>, input_len: u64) -> Result<Self, DecodeError> {
        let input_len = i64::try_from(input_len).map_err(|_| DecodeError::Internal)?;
        let mut slot = SlotOwner::new(read);
        let handle = slot.open(input_len).ok_or(DecodeError::Internal)?;
        Ok(Self {
            handle,
            _slot: slot,
        })
    }

    /// Reads the file's header (libjpeg's `jpeg_read_header`).
    ///
    /// A structure libjpeg cannot read is not an error here: libjpeg's error path traps, and the host maps the trap to
    /// malformed-input.
    ///
    /// # Errors
    ///
    /// [`DecodeError::Malformed`] for a file with tables and no image, [`DecodeError::Unsupported`] for a precision other than
    /// 8 (the shim refuses it before libjpeg's 12- and 16-bit code can run), and [`DecodeError::Internal`] for a component
    /// count the shim cannot report.
    pub fn read_header(&mut self) -> Result<Header, DecodeError> {
        match self.handle.read_header() {
            1 => {}
            3 => return Err(DecodeError::Unsupported),
            _ => return Err(DecodeError::Malformed),
        }
        let fields = self.handle.header_fields();
        Ok(Header {
            width: fields.width,
            height: fields.height,
            components: u32::try_from(fields.components).map_err(|_| DecodeError::Internal)?,
            jpeg_color_space: fields.jpeg_color_space,
            progressive: fields.progressive,
            arithmetic: fields.arithmetic,
        })
    }
}
