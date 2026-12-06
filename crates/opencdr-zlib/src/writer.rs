//! The streaming zlib writer: header, raw DEFLATE from miniz_oxide at level 6, Adler-32 trailer.

use adler2::Adler32;
use alloc::boxed::Box;
use miniz_oxide::DataFormat;
use miniz_oxide::deflate::CompressionLevel;
use miniz_oxide::deflate::core::{CompressorOxide, TDEFLFlush, TDEFLStatus, compress_to_output};

use crate::ZlibError;

/// The zlib header of a level-6 stream with a 32 KiB window (RFC 1950 section 2.2): CMF `0x78`, FLG
/// `0x9C` (FLEVEL 2, the default level, and FCHECK making the 16-bit value a multiple of 31).
const HEADER: [u8; 2] = [0x78, 0x9C];

/// A zlib stream at level 6 whose compressed bytes go to `sink` as miniz produces them.
///
/// The sink is `FnMut(&[u8]) -> Result<(), E>`; each call receives one run of compressed bytes, never
/// more than miniz's local output buffer (85,196 bytes). The first call carries the zlib header, so
/// nothing is written before the first [`write`](Self::write) or [`finish`](Self::finish).
///
/// After any error the writer is unusable: every later call returns [`ZlibError::Internal`].
pub struct ZlibWriter<S> {
    compressor: Box<CompressorOxide>,
    adler: Adler32,
    sink: S,
    started: bool,
    failed: bool,
}

impl<S> ZlibWriter<S> {
    /// Starts a stream at level 6 that will write to `sink`.
    pub fn new(sink: S) -> Self {
        let compressor =
            CompressorOxide::with_format_and_level(DataFormat::Raw, CompressionLevel::DefaultLevel);
        Self {
            compressor: Box::new(compressor),
            adler: Adler32::new(),
            sink,
            started: false,
            failed: false,
        }
    }
}

impl<E, S: FnMut(&[u8]) -> Result<(), E>> ZlibWriter<S> {
    /// Compresses `data` and passes the compressed bytes that are ready to the sink.
    ///
    /// Input is consumed in full: miniz keeps what it has not yet emitted in its own window, so a
    /// later call or [`finish`](Self::finish) completes the stream.
    pub fn write(&mut self, data: &[u8]) -> Result<(), ZlibError<E>> {
        self.start()?;
        self.adler.write_slice(data);
        let mut rest = data;
        while !rest.is_empty() {
            let (_, consumed, _) = self.pump(rest, TDEFLFlush::None)?;
            rest = rest.get(consumed..).ok_or(ZlibError::Internal)?;
        }
        Ok(())
    }

    /// Ends the DEFLATE stream and writes the Adler-32 trailer of every byte written so far.
    pub fn finish(mut self) -> Result<(), ZlibError<E>> {
        self.start()?;
        loop {
            let (status, _, _) = self.pump(&[], TDEFLFlush::Finish)?;
            if status == TDEFLStatus::Done {
                break;
            }
        }
        let checksum = self.adler.checksum().to_be_bytes();
        self.emit(&checksum)
    }

    /// Writes the zlib header once, before the first byte of compressed data.
    fn start(&mut self) -> Result<(), ZlibError<E>> {
        if self.failed {
            return Err(ZlibError::Internal);
        }
        if !self.started {
            self.started = true;
            self.emit(&HEADER)?;
        }
        Ok(())
    }

    /// Runs one compressor call. Returns the status, the input consumed and the output produced.
    ///
    /// A call that makes no progress at all is a compressor fault, reported as `Internal`, so every
    /// loop above terminates whatever the compressor does.
    fn pump(
        &mut self,
        input: &[u8],
        flush: TDEFLFlush,
    ) -> Result<(TDEFLStatus, usize, usize), ZlibError<E>> {
        let sink = &mut self.sink;
        let mut produced = 0usize;
        let mut failure: Option<E> = None;
        let (status, consumed) =
            compress_to_output(&mut self.compressor, input, flush, |chunk: &[u8]| {
                produced = produced.saturating_add(chunk.len());
                match sink(chunk) {
                    Ok(()) => true,
                    Err(e) => {
                        failure = Some(e);
                        false
                    }
                }
            });
        if let Some(e) = failure {
            self.failed = true;
            return Err(ZlibError::Sink(e));
        }
        let progressed = consumed > 0 || produced > 0;
        match status {
            TDEFLStatus::Okay if progressed => Ok((status, consumed, produced)),
            TDEFLStatus::Done => Ok((status, consumed, produced)),
            _ => {
                self.failed = true;
                Err(ZlibError::Internal)
            }
        }
    }

    /// Passes bytes to the sink, poisoning the writer if the sink refuses them.
    fn emit(&mut self, bytes: &[u8]) -> Result<(), ZlibError<E>> {
        match (self.sink)(bytes) {
            Ok(()) => Ok(()),
            Err(e) => {
                self.failed = true;
                Err(ZlibError::Sink(e))
            }
        }
    }
}
