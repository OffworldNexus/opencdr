//! The arithmetic of the guest's heap (docs/design/images-ir.md section 4.3): the 16-byte header in front of every block, the
//! block layouts and the checked sizes. Pure: no pointer is touched here, so the native tests run it. `ffi` does the
//! memory, and asks this module for every size and layout first. The tests are the focused overflow-safe size computation
//! of TESTING_PLAN section 8 (policy and limit arithmetic), not an end-to-end story.

use core::alloc::Layout;

/// The bytes before every block's payload. The first word holds the payload size; the rest is padding, so the payload
/// starts on a 16-byte boundary.
pub const HEADER: usize = 16;
/// The alignment of every block, header and payload alike.
pub const ALIGN: usize = 16;

/// The layout of a block with `size` payload bytes behind its header, or `None` when the total overflows or no valid
/// layout exists. A request the layout refuses is refused, never wrapped.
#[must_use]
pub fn block_layout(size: usize) -> Option<Layout> {
    let total = size.checked_add(HEADER)?;
    Layout::from_size_align(total, ALIGN).ok()
}

/// The payload size of `count` elements of `size` bytes (`calloc`), or `None` when the product overflows.
#[must_use]
pub fn calloc_size(count: usize, size: usize) -> Option<usize> {
    count.checked_mul(size)
}

#[cfg(test)]
mod tests {
    use super::{ALIGN, HEADER, block_layout, calloc_size};

    #[test]
    fn focused_overflow_safe_sizes_give_sixteen_byte_aligned_blocks_behind_a_header() {
        // A zero-byte request is one unique minimal block: the header alone, aligned to 16 bytes.
        let minimal = block_layout(0).map(|layout| (layout.size(), layout.align()));
        assert_eq!(minimal, Some((HEADER, ALIGN)));
        let block = block_layout(100).map(|layout| (layout.size(), layout.align()));
        assert_eq!(block, Some((HEADER + 100, ALIGN)));
    }

    #[test]
    fn focused_overflow_safe_sizes_refuse_wraparound_before_any_allocation() {
        // The header add wraps at the top of the range: refused, not a block of 15 bytes.
        assert_eq!(block_layout(usize::MAX), None);
        assert_eq!(block_layout(usize::MAX - (HEADER - 1)), None);
        // Past the largest valid layout (isize::MAX) the layout is refused even without a wrap.
        assert_eq!(block_layout(isize::MAX.unsigned_abs()), None);
        // calloc multiplies with the same discipline.
        assert_eq!(calloc_size(usize::MAX, 2), None);
        assert_eq!(calloc_size(3, 4), Some(12));
    }
}
