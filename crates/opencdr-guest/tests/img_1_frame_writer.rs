//! IMG-1: a decoder's output reaches the host one complete IR v1 frame per `write` call, each the
//! canonical encoding that the verifier and the encoder read back.

use std::cell::Cell;
use std::error::Error;

use opencdr_guest::{ColorSpace, Frame, FrameWriter, GuestError, ImageHeader, Layout};

type TestResult = Result<(), Box<dyn Error>>;

const ROWS: &[u8] = &[10, 20, 30, 40, 50, 60];

/// A one-page, one-frame, two-pixel RGB8 image: `Begin`, `ImageHeader`, `FrameStart`, `Rows`, `End`.
fn one_pixel_pair() -> Result<Vec<Frame<'static>>, Box<dyn Error>> {
    Ok(vec![
        Frame::Begin,
        Frame::Header(ImageHeader {
            width: 2,
            height: 1,
            layout: Layout::Rgb8,
            color_space: ColorSpace::from_code(1)?,
            frame_count: 1,
            loop_count: 0,
            meta_count: 0,
            page_count: 1,
        }),
        Frame::FrameStart { delay_ms: 0 },
        Frame::Rows(ROWS),
        Frame::End,
    ])
}

#[test]
fn img_1_each_write_call_carries_one_complete_frame() -> TestResult {
    let frames = one_pixel_pair()?;
    let calls: std::cell::RefCell<Vec<Vec<u8>>> = std::cell::RefCell::new(Vec::new());
    {
        let mut writer = FrameWriter::new(|bytes: &[u8]| {
            calls.borrow_mut().push(bytes.to_vec());
            i64::try_from(bytes.len()).unwrap_or(-1)
        });
        for frame in &frames {
            writer.write_frame(frame)?;
        }
    }
    let calls = calls.into_inner();
    assert_eq!(calls.len(), frames.len(), "one host call per frame");
    for (call, frame) in calls.iter().zip(&frames) {
        let mut canonical = Vec::new();
        frame.encode(&mut canonical)?;
        assert_eq!(call, &canonical, "the call is the frame's canonical bytes");
        let rows_len = match frame {
            Frame::Rows(rows) => u64::try_from(rows.len())?,
            _ => 0,
        };
        let (read, rest) = Frame::read_expected(call, frame.tag(), rows_len)?;
        assert_eq!(read, *frame, "the verifier reads the same frame back");
        assert!(rest.is_empty(), "nothing follows the frame in its call");
    }
    Ok(())
}

#[test]
fn img_1_a_frame_is_never_written_in_pieces() -> TestResult {
    let sizes = Cell::new(Vec::new());
    let mut writer = FrameWriter::new(|bytes: &[u8]| {
        let mut seen = sizes.take();
        seen.push(bytes.len());
        sizes.set(seen);
        i64::try_from(bytes.len()).unwrap_or(-1)
    });
    writer.write_frame(&Frame::Begin)?;
    writer.write_frame(&Frame::End)?;
    // `Begin` is an 8-byte prefix and a 8-byte body (magic, version, kind); `End` is the prefix alone.
    assert_eq!(sizes.take(), vec![16, 8]);
    Ok(())
}

#[test]
fn img_1_host_refusal_and_short_or_long_counts_are_typed_errors() -> TestResult {
    let calls = Cell::new(0_usize);
    let refuse_second = |bytes: &[u8]| {
        calls.set(calls.get().saturating_add(1));
        if calls.get() == 2 {
            -1
        } else {
            i64::try_from(bytes.len()).unwrap_or(-1)
        }
    };
    let mut writer = FrameWriter::new(refuse_second);
    writer.write_frame(&Frame::Begin)?;
    assert_eq!(writer.write_frame(&Frame::End), Err(GuestError::Refused));
    assert_eq!(calls.get(), 2, "the refusal is the second call");

    let mut short = FrameWriter::new(|bytes: &[u8]| {
        i64::try_from(bytes.len()).map_or(-1, |len| len.saturating_sub(1))
    });
    assert_eq!(
        short.write_frame(&Frame::Begin),
        Err(GuestError::ShortWrite)
    );

    let mut long = FrameWriter::new(|bytes: &[u8]| {
        i64::try_from(bytes.len()).map_or(-1, |len| len.saturating_add(1))
    });
    assert_eq!(long.write_frame(&Frame::End), Err(GuestError::Refused));

    let mut negative = FrameWriter::new(|_: &[u8]| -7);
    assert_eq!(negative.write_frame(&Frame::End), Err(GuestError::Refused));
    Ok(())
}
