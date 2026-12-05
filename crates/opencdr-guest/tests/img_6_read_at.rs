//! IMG-6: the positional read loops over short counts, stops at the end of the input and turns every
//! refusal, and every count the call cannot have, into a typed error that stops the loop.

use std::cell::Cell;

use opencdr_guest::{GuestError, read_at};

/// An in-memory `read` import that returns at most `chunk` bytes per call, like a short-reading host.
fn host(input: &[u8], chunk: usize) -> impl FnMut(u64, &mut [u8]) -> i64 + '_ {
    move |offset, buf| {
        let Ok(start) = usize::try_from(offset) else {
            return 0;
        };
        let Some(rest) = input.get(start..) else {
            return 0;
        };
        let count = rest.len().min(buf.len()).min(chunk);
        let (Some(src), Some(dst)) = (rest.get(..count), buf.get_mut(..count)) else {
            return -1;
        };
        dst.copy_from_slice(src);
        i64::try_from(count).unwrap_or(-1)
    }
}

#[test]
fn img_6_read_at_loops_over_short_counts_until_the_buffer_is_full() {
    let input = b"0123456789";
    let calls = Cell::new(0_usize);
    let mut source = host(input, 3);
    let mut counted = |offset: u64, buf: &mut [u8]| {
        calls.set(calls.get().saturating_add(1));
        source(offset, buf)
    };
    let mut buf = [0_u8; 8];
    assert_eq!(read_at(&mut counted, 1, &mut buf), Ok(8));
    assert_eq!(&buf, b"12345678");
    assert_eq!(calls.get(), 3, "counts of 3, 3 and 2");
}

#[test]
fn img_6_read_at_stops_at_the_end_of_the_input() {
    let mut buf = [0_u8; 8];
    assert_eq!(read_at(host(b"hello", 8), 2, &mut buf), Ok(3));
    assert_eq!(buf.get(..3), Some(&b"llo"[..]));
    assert_eq!(read_at(host(b"abc", 8), 10, &mut buf), Ok(0));
}

#[test]
fn img_6_read_at_refusals_and_impossible_counts_are_typed_and_stop_the_loop() {
    let calls = Cell::new(0_usize);
    let refuse_second = |_: u64, buf: &mut [u8]| {
        calls.set(calls.get().saturating_add(1));
        if calls.get() == 2 {
            -1
        } else {
            i64::try_from(buf.len().min(2)).unwrap_or(-1)
        }
    };
    let mut buf = [0_u8; 8];
    assert_eq!(
        read_at(refuse_second, 0, &mut buf),
        Err(GuestError::Refused)
    );
    assert_eq!(calls.get(), 2, "the loop stops at the refusal");

    let too_many =
        |_: u64, buf: &mut [u8]| i64::try_from(buf.len()).map_or(-1, |n| n.saturating_add(1));
    assert_eq!(read_at(too_many, 0, &mut buf), Err(GuestError::Refused));

    let below_minus_one = |_: u64, _: &mut [u8]| -2;
    assert_eq!(
        read_at(below_minus_one, 0, &mut buf),
        Err(GuestError::Refused)
    );

    // The first call reads one byte at the largest offset; the next offset would overflow `u64`.
    let first_byte_at_the_end = |_: u64, buf: &mut [u8]| i64::from(!buf.is_empty());
    let mut two = [0_u8; 2];
    assert_eq!(
        read_at(first_byte_at_the_end, u64::MAX, &mut two),
        Err(GuestError::Refused)
    );
}
