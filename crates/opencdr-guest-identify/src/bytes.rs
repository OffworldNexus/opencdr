//! Bounded byte probes over the prefix. Every probe is a `get`, so no offset can leave the slice.

/// Whether `pattern` occurs in `bytes` at `offset`. An offset whose pattern runs past the end is
/// `false`, never a panic.
pub(crate) fn at(bytes: &[u8], offset: usize, pattern: &[u8]) -> bool {
    offset
        .checked_add(pattern.len())
        .and_then(|end| bytes.get(offset..end))
        .is_some_and(|window| window == pattern)
}

/// The byte at `offset`, if the prefix reaches it.
pub(crate) fn byte(bytes: &[u8], offset: usize) -> Option<u8> {
    bytes.get(offset).copied()
}
