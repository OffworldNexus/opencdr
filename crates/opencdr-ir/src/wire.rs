//! Little-endian readers and the fallible byte writer. Nothing here indexes or panics: every read is
//! a checked split, and every write reserves its memory before it copies.

use crate::error::IrError;

/// A forward-only cursor over borrowed bytes. Every read fails with `Truncated` at the end.
pub(crate) struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    pub(crate) const fn new(bytes: &'a [u8]) -> Self {
        Self { rest: bytes }
    }

    pub(crate) const fn remaining(&self) -> usize {
        self.rest.len()
    }

    pub(crate) fn into_rest(self) -> &'a [u8] {
        self.rest
    }

    pub(crate) fn take(&mut self, count: usize) -> Result<&'a [u8], IrError> {
        let (head, tail) = self
            .rest
            .split_at_checked(count)
            .ok_or(IrError::Truncated)?;
        self.rest = tail;
        Ok(head)
    }

    pub(crate) fn array<const N: usize>(&mut self) -> Result<[u8; N], IrError> {
        let head = self.take(N)?;
        <[u8; N]>::try_from(head).map_err(|_| IrError::Truncated)
    }

    pub(crate) fn u8(&mut self) -> Result<u8, IrError> {
        let [byte] = self.array::<1>()?;
        Ok(byte)
    }

    pub(crate) fn u16(&mut self) -> Result<u16, IrError> {
        Ok(u16::from_le_bytes(self.array()?))
    }

    pub(crate) fn i16(&mut self) -> Result<i16, IrError> {
        Ok(i16::from_le_bytes(self.array()?))
    }

    pub(crate) fn u32(&mut self) -> Result<u32, IrError> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    pub(crate) fn i32(&mut self) -> Result<i32, IrError> {
        Ok(i32::from_le_bytes(self.array()?))
    }
}

/// Appends `bytes` to `out`, reserving the memory first.
pub(crate) fn push_bytes(out: &mut Vec<u8>, bytes: &[u8]) -> Result<(), IrError> {
    out.try_reserve(bytes.len())
        .map_err(|_| IrError::Allocation)?;
    out.extend_from_slice(bytes);
    Ok(())
}

/// Appends one element to `out`, reserving the memory first.
pub(crate) fn push_one<T>(out: &mut Vec<T>, value: T) -> Result<(), IrError> {
    out.try_reserve(1).map_err(|_| IrError::Allocation)?;
    out.push(value);
    Ok(())
}

/// Copies `bytes` into a new vector, reserving the memory first.
pub(crate) fn copy_bytes(bytes: &[u8]) -> Result<Vec<u8>, IrError> {
    let mut out = Vec::new();
    push_bytes(&mut out, bytes)?;
    Ok(out)
}

/// Checks that a frame body has exactly the length its tag fixes.
pub(crate) fn expect_body(tag: u32, body: &[u8], expected: u64) -> Result<(), IrError> {
    let found = u64::try_from(body.len()).unwrap_or(u64::MAX);
    if found == expected {
        Ok(())
    } else {
        Err(IrError::BodyLength {
            tag,
            expected,
            found,
        })
    }
}

/// Checks that a frame body is at least `minimum` bytes long.
pub(crate) fn expect_at_least(tag: u32, body: &[u8], minimum: u64) -> Result<(), IrError> {
    let found = u64::try_from(body.len()).unwrap_or(u64::MAX);
    if found >= minimum {
        Ok(())
    } else {
        Err(IrError::BodyLength {
            tag,
            expected: minimum,
            found,
        })
    }
}

/// A length or count as its `u32` wire field, refusing what does not fit.
pub(crate) fn u32_len(count: usize) -> Result<u32, IrError> {
    u32::try_from(count).map_err(|_| IrError::TooLarge)
}
