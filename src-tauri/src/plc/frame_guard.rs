//! =============================================================================
//! Checks Modbus TCP requests before they reach the tokio-modbus decoder.
//!
//! The decoder of tokio-modbus 0.16 and 0.17 trusts the item count of a write
//! request: FC15 with more coils than data bytes indexes past the data, and the
//! `quantity * 2` of FC16 and FC23 can overflow. Both panic before our service
//! is called, so the write gate cannot help, and with `panic = "abort"` one frame
//! from a client would end the whole application.
//!
//! `FrameGuard` wraps the client socket and hands over only complete, consistent
//! frames. A malformed one is a read error, which ends that connection alone.
//! =============================================================================
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

use std::future::Future;
use std::io;
use std::pin::Pin;
use std::task::{ready, Context, Poll};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::sync::OwnedSemaphorePermit;
use tokio::time::{sleep, Instant, Sleep};

/// Transaction id, protocol id and length: the part the length does not count.
const PREFIX_LEN: usize = 6;
/// Smallest value of the length field: unit id and function code.
const MIN_LENGTH: usize = 2;
/// Largest value of the length field: unit id and the 253 bytes a PDU may have.
const MAX_LENGTH: usize = 254;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
enum FrameError {
    #[error("malformed Modbus frame: length {0} is outside {MIN_LENGTH}..={MAX_LENGTH}")]
    Length(usize),
    #[error("malformed Modbus frame: FC{function} is shorter than its fixed fields")]
    TooShort { function: u8 },
    #[error("malformed Modbus frame: FC{function} announces {quantity} items in {bytes} bytes")]
    Quantity {
        function: u8,
        quantity: u16,
        bytes: u8,
    },
}

impl From<FrameError> for io::Error {
    fn from(e: FrameError) -> Self {
        Self::new(io::ErrorKind::InvalidData, e)
    }
}

/// Size of the first frame in `bytes` once it is complete and checked, or `None`
/// while more bytes are needed.
fn checked_frame(bytes: &[u8]) -> Result<Option<usize>, FrameError> {
    let Some((&[_, _, _, _, hi, lo], rest)) = bytes.split_first_chunk::<PREFIX_LEN>() else {
        return Ok(None);
    };
    let length = usize::from(u16::from_be_bytes([hi, lo]));
    if !(MIN_LENGTH..=MAX_LENGTH).contains(&length) {
        return Err(FrameError::Length(length));
    }
    let Some([_unit, pdu @ ..]) = rest.get(..length) else {
        return Ok(None);
    };
    check_pdu(pdu)?;
    Ok(Some(PREFIX_LEN.saturating_add(length)))
}

/// Reject the requests the decoder panics on. It handles all other bad PDUs
/// itself, by returning an error.
fn check_pdu(pdu: &[u8]) -> Result<(), FrameError> {
    let (function, quantity, bytes) = match *pdu {
        // FC15 and FC16: address, quantity, byte count.
        [function @ (0x0F | 0x10), _, _, hi, lo, bytes, ..] => (function, [hi, lo], bytes),
        // FC23: read address and quantity, then the same fields for the write.
        [function @ 0x17, _, _, _, _, _, _, hi, lo, bytes, ..] => (function, [hi, lo], bytes),
        [function @ (0x0F | 0x10 | 0x17), ..] => return Err(FrameError::TooShort { function }),
        _ => return Ok(()),
    };
    let quantity = u16::from_be_bytes(quantity);
    let expected = if function == 0x0F {
        u32::from(quantity).div_ceil(8)
    } else {
        u32::from(quantity).saturating_mul(2)
    };
    if u32::from(bytes) != expected {
        return Err(FrameError::Quantity {
            function,
            quantity,
            bytes,
        });
    }
    Ok(())
}

/// Client transport that lets only checked frames through to the decoder.
pub(super) struct FrameGuard<T> {
    inner: T,
    /// Received and not handed over yet: `checked` good bytes, then the start of
    /// the next frame. Refilled only when nothing checked is left, so it holds
    /// less than one frame and one read.
    buffer: Vec<u8>,
    checked: usize,
    /// Set for good by the first malformed frame.
    malformed: Option<FrameError>,
    /// The place of this client among those the server takes, free again with it.
    _seat: Option<OwnedSemaphorePermit>,
    /// Ends a client that sends nothing, or only parts of a frame.
    idle: Option<Patience>,
}

/// How long a frame may take from its first byte to its last one. A client that sends a byte
/// now and then would hold its place for good.
const FRAME_LIMIT: Duration = Duration::from_secs(10);

struct Patience {
    /// How long a client may send no whole frame.
    limit: Duration,
    whole: Instant,
    /// When the frame that is not whole yet has begun.
    begun: Option<Instant>,
    clock: Pin<Box<Sleep>>,
}

impl Patience {
    fn new(limit: Duration) -> Self {
        Self {
            limit,
            whole: Instant::now(),
            begun: None,
            clock: Box::pin(sleep(limit)),
        }
    }

    /// After something was received: did it complete a frame, and is there a part of one?
    fn received(&mut self, whole: bool, part: bool) {
        let now = Instant::now();
        if whole {
            self.whole = now;
            self.begun = None;
        }
        self.begun = part.then(|| self.begun.unwrap_or(now));
        let idle = self.whole.checked_add(self.limit).unwrap_or(now);
        let frame = self.begun.and_then(|begun| begun.checked_add(FRAME_LIMIT));
        self.clock
            .as_mut()
            .reset(frame.map_or(idle, |f| f.min(idle)));
    }
}

impl<T> FrameGuard<T> {
    pub(super) fn new(inner: T) -> Self {
        Self {
            inner,
            buffer: Vec::new(),
            checked: 0,
            malformed: None,
            _seat: None,
            idle: None,
        }
    }

    /// The same for one of a limited number of clients, which leaves when no whole
    /// frame came from it for `limit`. Without this a client that lost its network, or
    /// opens connections and forgets them, would hold its place for good.
    pub(super) fn seated(inner: T, seat: OwnedSemaphorePermit, limit: Duration) -> Self {
        Self {
            _seat: Some(seat),
            idle: Some(Patience::new(limit)),
            ..Self::new(inner)
        }
    }

    /// Extend `checked` over every complete frame, up to a malformed one.
    fn check_buffer(&mut self) {
        while let Some(rest) = self.buffer.get(self.checked..) {
            match checked_frame(rest) {
                Ok(Some(size)) => self.checked = self.checked.saturating_add(size),
                Ok(None) => return,
                Err(e) => {
                    self.malformed = Some(e);
                    return;
                }
            }
        }
    }

    /// Move checked bytes to `out`, as many as fit.
    fn hand_over(&mut self, out: &mut ReadBuf<'_>) {
        let size = self.checked.min(out.remaining());
        if let Some(bytes) = self.buffer.get(..size) {
            out.put_slice(bytes);
            self.buffer.drain(..size);
            self.checked = self.checked.saturating_sub(size);
        }
    }
}

impl<T: AsyncRead + Unpin> AsyncRead for FrameGuard<T> {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        out: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        loop {
            if this.checked > 0 {
                this.hand_over(out);
                return Poll::Ready(Ok(()));
            }
            // After the frames ahead of it, so that they still get their replies.
            if let Some(e) = this.malformed {
                return Poll::Ready(Err(e.into()));
            }
            let mut chunk = [0u8; 1024];
            let mut chunk = ReadBuf::new(&mut chunk);
            match Pin::new(&mut this.inner).poll_read(cx, &mut chunk) {
                Poll::Ready(read) => read?,
                Poll::Pending => {
                    if let Some(patience) = &mut this.idle {
                        ready!(patience.clock.as_mut().poll(cx));
                        return Poll::Ready(Err(io::ErrorKind::TimedOut.into()));
                    }
                    return Poll::Pending;
                }
            }
            if chunk.filled().is_empty() {
                return Poll::Ready(if this.buffer.is_empty() {
                    Ok(())
                } else {
                    Err(io::ErrorKind::UnexpectedEof.into())
                });
            }
            this.buffer.extend_from_slice(chunk.filled());
            this.check_buffer();
            if let Some(patience) = &mut this.idle {
                patience.received(this.checked > 0, this.buffer.len() > this.checked);
            }
        }
    }
}

impl<T: AsyncWrite + Unpin> AsyncWrite for FrameGuard<T> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.get_mut().inner).poll_write(cx, bytes)
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_shutdown(cx)
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests {
    use super::*;
    use tokio::io::AsyncReadExt;
    use tokio_modbus::bytes::Bytes;
    use tokio_modbus::Request;

    fn frame(pdu: &[u8]) -> Vec<u8> {
        let [hi, lo] = u16::try_from(pdu.len() + 1).unwrap().to_be_bytes();
        [&[0, 1, 0, 0, hi, lo, 1], pdu].concat()
    }

    /// What the decoder gets from `stream`, and how the stream ends for it.
    async fn read_all(stream: &[u8]) -> (Vec<u8>, io::Result<()>) {
        let mut guard = FrameGuard::new(stream);
        let mut received = Vec::new();
        let mut out = [0u8; 5];
        loop {
            match guard.read(&mut out).await {
                Ok(0) => return (received, Ok(())),
                Ok(n) => received.extend_from_slice(&out[..n]),
                Err(e) => return (received, Err(e)),
            }
        }
    }

    /// Runs the real decoder on every PDU the guard accepts; a panic fails the test.
    fn decode_if_accepted(pdu: &[u8]) -> bool {
        let accepted = check_pdu(pdu).is_ok();
        if accepted {
            let _ = Request::try_from(Bytes::copy_from_slice(pdu));
        }
        accepted
    }

    #[test]
    fn decoder_survives_every_accepted_quantity() {
        let mut accepted = 0;
        for quantity in 0..=u16::MAX {
            let [hi, lo] = quantity.to_be_bytes();
            let packed = quantity.div_ceil(8).to_le_bytes()[0];
            let doubled = quantity.wrapping_mul(2).to_le_bytes()[0];
            for count in [0, 1, packed, doubled, 247, 255] {
                for data in [0, usize::from(count).min(243)] {
                    for head in [
                        &[0x0F, 0, 0, hi, lo, count][..],
                        &[0x10, 0, 0, hi, lo, count],
                        &[0x17, 0, 0, 0, 1, 0, 0, hi, lo, count],
                    ] {
                        let pdu = [head, &vec![0xFF; data]].concat();
                        accepted += u32::from(decode_if_accepted(&pdu));
                    }
                }
            }
        }
        assert!(accepted > 0);
    }

    #[test]
    fn decoder_survives_every_function_code_at_every_length() {
        for function in 0..=u8::MAX {
            for len in 0..MAX_LENGTH - 1 {
                for fill in [0x00, 0x01, 0x80, 0xFF] {
                    let pdu = [&[function][..], &vec![fill; len]].concat();
                    let accepted = decode_if_accepted(&pdu);
                    assert!(accepted || matches!(function, 0x0F | 0x10 | 0x17));
                }
            }
        }
    }

    #[test]
    fn length_field_limits() {
        for (length, expected) in [
            (0, Err(FrameError::Length(0))),
            (1, Err(FrameError::Length(1))),
            (2, Ok(None)),
            (254, Ok(None)),
            (255, Err(FrameError::Length(255))),
            (0xFFFF, Err(FrameError::Length(0xFFFF))),
        ] {
            let [hi, lo] = u16::to_be_bytes(length);
            assert_eq!(checked_frame(&[0, 1, 0, 0, hi]), Ok(None));
            assert_eq!(checked_frame(&[0, 1, 0, 0, hi, lo]), expected);
        }
    }

    #[tokio::test]
    async fn passes_frames_unchanged_and_ends_cleanly() {
        let long = frame(&[0x41; 253]);
        let stream = [&frame(&[0x11])[..], &long, &frame(&[3, 0, 0, 0, 1])].concat();
        let (received, end) = read_all(&stream).await;
        assert_eq!(received, stream);
        end.unwrap();
    }

    #[tokio::test]
    async fn malformed_frame_ends_the_stream_for_good() {
        let good = frame(&[3, 0, 0, 0, 1]);
        let stream = [&good[..], &frame(&[0x0F, 0, 0, 0, 16, 1, 0xFF]), &good].concat();
        let (received, end) = read_all(&stream).await;
        assert_eq!(received, good);
        assert_eq!(end.unwrap_err().kind(), io::ErrorKind::InvalidData);

        let mut guard = FrameGuard::new(&stream[good.len()..]);
        for _ in 0..3 {
            assert!(guard.read(&mut [0u8; 64]).await.is_err());
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_silent_client_is_ended_and_gives_its_place_back() {
        let seats = std::sync::Arc::new(tokio::sync::Semaphore::new(1));
        let seat = seats.clone().try_acquire_owned().unwrap();
        let (mut client, server) = tokio::io::duplex(64);
        let mut guard = FrameGuard::seated(server, seat, Duration::from_secs(60));
        let started = Instant::now();
        let good = frame(&[3, 0, 0, 0, 1]);
        let talk = async {
            sleep(Duration::from_secs(50)).await;
            tokio::io::AsyncWriteExt::write_all(&mut client, &good)
                .await
                .unwrap();
        };
        let mut out = [0u8; 64];
        let (read, ()) = tokio::join!(guard.read(&mut out), talk);
        assert_eq!(read.unwrap(), good.len());
        let end = guard.read(&mut out).await.unwrap_err();
        assert_eq!(end.kind(), io::ErrorKind::TimedOut);
        // Counted from the last frame, not from the connection.
        assert_eq!(started.elapsed().as_secs(), 110);
        assert_eq!(seats.available_permits(), 0);
        drop(guard);
        assert_eq!(seats.available_permits(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn a_client_that_sends_byte_by_byte_is_ended() {
        let seats = std::sync::Arc::new(tokio::sync::Semaphore::new(1));
        let seat = seats.try_acquire_owned().unwrap();
        let (mut client, server) = tokio::io::duplex(64);
        let mut guard = FrameGuard::seated(server, seat, Duration::from_secs(900));
        let good = frame(&[3, 0, 0, 0, 1]);
        let started = Instant::now();
        let drip = async {
            // One whole frame first: its time does not count for the next one.
            sleep(Duration::from_secs(20)).await;
            let _ = tokio::io::AsyncWriteExt::write_all(&mut client, &good).await;
            loop {
                sleep(Duration::from_secs(3)).await;
                let _ = tokio::io::AsyncWriteExt::write_all(&mut client, &good[..1]).await;
            }
        };
        let mut out = [0u8; 64];
        let read = async {
            assert_eq!(guard.read(&mut out).await.unwrap(), good.len());
            guard.read(&mut out).await.unwrap_err()
        };
        let end = tokio::select! {
            end = read => end,
            () = drip => unreachable!(),
        };
        assert_eq!(end.kind(), io::ErrorKind::TimedOut);
        assert_eq!(started.elapsed().as_secs(), 33);
    }

    #[tokio::test]
    async fn stream_cut_inside_a_frame_is_an_error() {
        let good = frame(&[3, 0, 0, 0, 1]);
        let stream = [&good[..], &good[..9]].concat();
        let (received, end) = read_all(&stream).await;
        assert_eq!(received, good);
        assert_eq!(end.unwrap_err().kind(), io::ErrorKind::UnexpectedEof);
    }
}
