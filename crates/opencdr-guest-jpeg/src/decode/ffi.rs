//! The decoder's one `unsafe` carve-out (docs/design/images-ir.md section 4.3; ADR-0001 decision 9). It holds the C allocator
//! that the libjpeg-turbo shim calls (`malloc`, `calloc`, `free`; libjpeg never calls `realloc`), the read callback the shim
//! pulls its input through (`opencdr_jpeg_read`), the declarations of the shim's wrappers (scripts/c-guest/jpeg/shim.c), the
//! [`SlotOwner`] that holds the reader the callback reaches, and the [`Handle`] that owns one open codec. Every size and
//! layout comes from `heap`, which checks it before any pointer is touched. Every other module of the guest is safe Rust.
//!
//! Each block is `heap::block_layout` long: `HEADER` bytes whose first word is the payload size, then the payload. Its base
//! is 16-byte aligned, so the payload is too.

#![allow(unsafe_code)]

use core::ffi::c_void;
use core::ptr::{NonNull, null_mut};
use std::alloc::{alloc, alloc_zeroed, dealloc};

use super::heap::{self, HEADER};

/// The largest chunk the shim asks for in one read: its buffer's size (`OPENCDR_JPEG_BUFFER` in scripts/c-guest/jpeg/shim.c).
const READ_CHUNK: usize = 4096;

// The shim's wrappers (scripts/c-guest/jpeg/shim.c), linked from libopencdr_jpeg.a. Each takes the opaque codec that
// `opencdr_jpeg_open` returned. Only the ones the decoder calls are declared.
unsafe extern "C" {
    fn opencdr_jpeg_open(ctx: *mut c_void, input_len: i64) -> *mut c_void;
    fn opencdr_jpeg_close(codec: *mut c_void);
    fn opencdr_jpeg_read_header(codec: *mut c_void) -> i32;
    fn opencdr_jpeg_image_width(codec: *mut c_void) -> u32;
    fn opencdr_jpeg_image_height(codec: *mut c_void) -> u32;
    fn opencdr_jpeg_num_components(codec: *mut c_void) -> i32;
    fn opencdr_jpeg_color_space(codec: *mut c_void) -> i32;
    fn opencdr_jpeg_progressive(codec: *mut c_void) -> i32;
    fn opencdr_jpeg_arithmetic(codec: *mut c_void) -> i32;
}

/// The slot the shim's context points at: the reader the codec pulls its input through.
pub(super) struct ReaderSlot<'a> {
    /// The reader, with the `read` import's shape: `(offset, buffer) -> count`.
    pub(super) read: &'a mut (dyn FnMut(u64, &mut [u8]) -> i64 + 'a),
}

/// The heap-owned [`ReaderSlot`]. The slot is leaked into a raw pointer once, when the owner is made, and the owner frees
/// it by hand in `Drop`; no `Box` is re-borrowed while the shim can call back through the pointer it took.
pub(super) struct SlotOwner<'a> {
    raw: NonNull<ReaderSlot<'a>>,
}

impl<'a> SlotOwner<'a> {
    /// Moves `read` into a heap slot and keeps the slot's raw pointer for the owner's life.
    pub(super) fn new(read: &'a mut (dyn FnMut(u64, &mut [u8]) -> i64 + 'a)) -> Self {
        let raw = NonNull::from(Box::leak(Box::new(ReaderSlot { read })));
        Self { raw }
    }

    /// Opens a shim codec on this slot. The shim keeps the slot's pointer until the returned handle drops, and the owner
    /// outlives every handle the codec holds (`codec::Codec` drops its handle first), so the pointer stays valid. Returns
    /// `None` when the shim cannot allocate its state.
    pub(super) fn open(&mut self, input_len: i64) -> Option<Handle> {
        // SAFETY: `self.raw` is the pointer `Box::leak` returned in `new`, and it is freed only in `Drop`. This `&mut self`
        // borrow is the only access to the slot while it lasts, and the shim reaches the slot only through the context
        // pointer `Handle::open` takes from the reference below.
        let slot = unsafe { self.raw.as_mut() };
        Handle::open(slot, input_len)
    }
}

impl Drop for SlotOwner<'_> {
    fn drop(&mut self) {
        // SAFETY: `self.raw` came from `Box::leak` in `new` and is reclaimed here, once. The codec drops its handle before
        // this owner (fields drop in declaration order), so the shim holds no pointer to the slot when it is freed.
        drop(unsafe { Box::from_raw(self.raw.as_ptr()) });
    }
}

/// One open shim codec, closed on drop. Its reader is the [`SlotOwner`]'s; the codec drops this handle before that owner.
pub(super) struct Handle {
    raw: NonNull<c_void>,
}

/// The header fields libjpeg has parsed, as the shim reports them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct RawHeader {
    /// The image width.
    pub(super) width: u32,
    /// The image height.
    pub(super) height: u32,
    /// The component count, as libjpeg stores it (an `int`).
    pub(super) components: i32,
    /// libjpeg's colour space of the file.
    pub(super) jpeg_color_space: i32,
    /// Whether the file is progressive.
    pub(super) progressive: bool,
    /// Whether the file is arithmetic-coded.
    pub(super) arithmetic: bool,
}

impl Handle {
    /// Opens a codec whose input is read through `slot`. The shim keeps the context pointer, taken here from `slot`, until
    /// the handle drops; the caller keeps the slot alive and unmoved for that long (see [`SlotOwner`]). Returns `None` when
    /// the shim cannot allocate its state.
    pub(super) fn open(slot: &mut ReaderSlot<'_>, input_len: i64) -> Option<Self> {
        let ctx: *mut c_void = core::ptr::from_mut(slot).cast();
        // SAFETY: `ctx` points at `slot`, which the caller keeps alive and in place until this handle drops. The shim stores
        // the pointer only between open and close, and passes it back to `opencdr_jpeg_read`, which reads it as a slot.
        let raw = unsafe { opencdr_jpeg_open(ctx, input_len) };
        NonNull::new(raw).map(|raw| Self { raw })
    }

    /// Reads the file's header. Returns libjpeg's status: `1` header read, `2` tables only, `3` a precision other than 8 (the
    /// shim's refusal, before libjpeg's 12- and 16-bit code can run), and `0` when libjpeg suspends (never, with this reader).
    pub(super) fn read_header(&mut self) -> i32 {
        // SAFETY: `self.raw` is the open codec. The handle is its only user, and it closes the codec only on drop.
        unsafe { opencdr_jpeg_read_header(self.raw.as_ptr()) }
    }

    /// The header fields of the file, after a successful [`Handle::read_header`].
    pub(super) fn header_fields(&mut self) -> RawHeader {
        let raw = self.raw.as_ptr();
        // SAFETY: as in `read_header`. The accessors read the header libjpeg has parsed and change nothing.
        unsafe {
            RawHeader {
                width: opencdr_jpeg_image_width(raw),
                height: opencdr_jpeg_image_height(raw),
                components: opencdr_jpeg_num_components(raw),
                jpeg_color_space: opencdr_jpeg_color_space(raw),
                progressive: opencdr_jpeg_progressive(raw) != 0,
                arithmetic: opencdr_jpeg_arithmetic(raw) != 0,
            }
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: `self.raw` is the codec `open` returned, and no call uses it after this. The shim frees its state.
        unsafe { opencdr_jpeg_close(self.raw.as_ptr()) };
    }
}

/// Allocates a block with `size` payload bytes (zeroed when asked) and returns its payload, or null when the size overflows
/// or the allocator refuses it.
fn allocate(size: usize, zeroed: bool) -> *mut c_void {
    let Some(layout) = heap::block_layout(size) else {
        return null_mut();
    };
    // SAFETY: `layout` has at least `HEADER` bytes and the power-of-two alignment `ALIGN`, as `heap::block_layout` checked.
    // The allocator returns null on failure, which is checked below.
    let base = unsafe {
        if zeroed {
            alloc_zeroed(layout)
        } else {
            alloc(layout)
        }
    };
    if base.is_null() {
        return null_mut();
    }
    // SAFETY: `base` is a fresh allocation of `layout.size()` bytes aligned to `ALIGN`, which is at least the alignment of
    // `usize`. The header is inside it, and nothing else refers to the block yet.
    unsafe { base.cast::<usize>().write(size) };
    // SAFETY: `HEADER` is less than the allocation's size, so the payload pointer stays inside the allocation.
    unsafe { base.add(HEADER).cast::<c_void>() }
}

/// The base of the block whose payload is `payload`, and the payload size it records.
///
/// # Safety
///
/// `payload` must be a payload that `allocate` returned and that is still live.
unsafe fn block_of(payload: *mut c_void) -> (*mut u8, usize) {
    // SAFETY: `payload` is a live block's payload (the caller's contract), so `HEADER` bytes precede it in the allocation.
    let base = unsafe { payload.cast::<u8>().sub(HEADER) };
    // SAFETY: `base` is the aligned header of that block, which holds the payload size `allocate` wrote.
    let size = unsafe { base.cast::<usize>().read() };
    (base, size)
}

/// `malloc`: a block of `size` bytes, or null. A zero-byte request is one unique minimal block.
#[unsafe(no_mangle)]
pub extern "C" fn malloc(size: usize) -> *mut c_void {
    allocate(size, false)
}

/// `calloc`: a zeroed block of `count * size` bytes, or null when the product overflows or the allocation fails.
#[unsafe(no_mangle)]
pub extern "C" fn calloc(count: usize, size: usize) -> *mut c_void {
    match heap::calloc_size(count, size) {
        Some(total) => allocate(total, true),
        None => null_mut(),
    }
}

/// `free`: releases a block. Null is a no-op, as in C.
///
/// # Safety
///
/// `payload` must be null or a live payload this allocator returned, and it is not used after the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn free(payload: *mut c_void) {
    if payload.is_null() {
        return;
    }
    // SAFETY: `payload` is a live payload this allocator returned (the caller's contract).
    let (base, size) = unsafe { block_of(payload) };
    let Some(layout) = heap::block_layout(size) else {
        return;
    };
    // SAFETY: `base` is the start of the block `allocate` made with exactly this layout, and it is freed once.
    unsafe { dealloc(base, layout) };
}

/// The shim's read callback: copies the input bytes `[offset, offset + len)` into `buf` through the reader in the slot that
/// `ctx` points at. It returns the count the reader gave (0 at the end of the input), or `-1` when the request is refused: a
/// length over the chunk, a null pointer, a negative argument, or a reader that claims more than it was asked for.
///
/// # Safety
///
/// `ctx` must be the [`ReaderSlot`] that [`Handle::open`] passed to the shim, and it must stay alive and in place until the
/// codec closes. `buf` must point to `len` writable bytes for the duration of the call. The shim is the only caller, and it
/// passes exactly that.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn opencdr_jpeg_read(
    ctx: *mut c_void,
    offset: i64,
    buf: *mut u8,
    len: i64,
) -> i64 {
    let (Ok(offset), Ok(len)) = (u64::try_from(offset), usize::try_from(len)) else {
        return -1;
    };
    if len > READ_CHUNK || buf.is_null() || ctx.is_null() {
        return -1;
    }
    // SAFETY: `buf` points to `len` writable bytes of the shim's source buffer (the caller's contract), and nothing else
    // borrows them during this call.
    let out = unsafe { core::slice::from_raw_parts_mut(buf, len) };
    // SAFETY: `ctx` is the slot `Handle::open` took (the caller's contract), alive and in place until the codec closes. The
    // shim is the only thing that reaches it while the codec is open, and it calls back one request at a time. The lifetime
    // in the cast is a name for the type, not a claim: the reader borrows only for the codec's life, which the owner keeps.
    let slot = unsafe { &mut *ctx.cast::<ReaderSlot<'static>>() };
    let got = (slot.read)(offset, out);
    match usize::try_from(got) {
        Ok(count) if count <= len => i64::try_from(count).unwrap_or(-1),
        _ => -1,
    }
}
