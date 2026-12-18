//! Fixed 32-byte binary frame layout and codec for MFP v2 file chunks and PTY console streams.
//!
//! Header layout (32 bytes):
//! - Byte `0` (`u8`): `version` — fixed at `1` (`0x01`)
//! - Byte `1` (`u8`): `kind` — [`BinaryFrameKind`]
//! - Bytes `2..4` (`[u8; 2]`): `reserved` — must be `[0x00, 0x00]`
//! - Bytes `4..20` (`[u8; 16]`): `session_id` — UUID in **big-endian** GUID byte order (must not be nil)
//! - Bytes `20..28` (`i64`, LE): `offset` — non-negative byte offset
//! - Bytes `28..32` (`u32`, LE): `payload_length` — must equal `frame.len() - 32` and `<= max_chunk_size`

use thiserror::Error;
use uuid::Uuid;

/// Fixed size of the MFP v2 binary frame header in bytes.
pub const BINARY_FRAME_HEADER_LEN: usize = 32;

/// Current binary codec version.
pub const BINARY_FRAME_VERSION: u8 = 1;

/// Default maximum payload size per frame (1 MiB).
pub const DEFAULT_MAX_CHUNK_SIZE: usize = 1_048_576;

/// Direction and semantic kind of a binary frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum BinaryFrameKind {
    /// Client → Daemon file upload chunk; answered with `mcsl.file.upload.ack`.
    UploadChunk = 1,
    /// Daemon → Client file download chunk immediately following `mcsl.file.download.read`.
    DownloadChunk = 2,
    /// Client → Daemon PTY console input bytes.
    ConsoleInput = 3,
    /// Daemon → Client PTY console output bytes.
    ConsoleOutput = 4,
}

impl BinaryFrameKind {
    /// Parse a wire byte into a [`BinaryFrameKind`].
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            1 => Some(Self::UploadChunk),
            2 => Some(Self::DownloadChunk),
            3 => Some(Self::ConsoleInput),
            4 => Some(Self::ConsoleOutput),
            _ => None,
        }
    }

    /// Return the wire representation of this kind.
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

/// Decoded 32-byte header of an MFP v2 binary frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BinaryFrameHeader {
    pub version: u8,
    pub kind: BinaryFrameKind,
    pub session_id: Uuid,
    pub offset: i64,
    pub payload_length: u32,
}

/// Borrowed view over a decoded binary frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BinaryFrameRef<'a> {
    pub header: BinaryFrameHeader,
    pub payload: &'a [u8],
}

/// Owned binary frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinaryFrame {
    pub header: BinaryFrameHeader,
    pub payload: Vec<u8>,
}

/// Validation errors returned when decoding or encoding a binary frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum BinaryFrameReadError {
    #[error("binary frame is shorter than {BINARY_FRAME_HEADER_LEN} bytes (got {actual})")]
    FrameTooShort { actual: usize },
    #[error("unsupported binary frame version: {version}")]
    UnsupportedVersion { version: u8 },
    #[error("unknown binary frame kind: {kind}")]
    UnknownKind { kind: u8 },
    #[error("reserved header bytes must be zero, got [{byte0:#04x}, {byte1:#04x}]")]
    ReservedNotZero { byte0: u8, byte1: u8 },
    #[error("session_id must not be all zeros")]
    EmptySessionId,
    #[error("offset must be non-negative (got {offset})")]
    NegativeOffset { offset: i64 },
    #[error("payload length mismatch: header declares {declared}, actual is {actual}")]
    PayloadLengthMismatch { declared: usize, actual: usize },
    #[error("payload length {actual} exceeds max_chunk_size {max}")]
    PayloadTooLarge { actual: usize, max: usize },
}

impl BinaryFrameHeader {
    /// Construct a new header with [`BINARY_FRAME_VERSION`].
    pub const fn new(
        kind: BinaryFrameKind,
        session_id: Uuid,
        offset: i64,
        payload_length: u32,
    ) -> Self {
        Self {
            version: BINARY_FRAME_VERSION,
            kind,
            session_id,
            offset,
            payload_length,
        }
    }

    /// Validate header invariants against `max_chunk_size`.
    pub fn validate(&self, max_chunk_size: usize) -> Result<(), BinaryFrameReadError> {
        if self.version != BINARY_FRAME_VERSION {
            return Err(BinaryFrameReadError::UnsupportedVersion {
                version: self.version,
            });
        }
        if self.session_id.is_nil() {
            return Err(BinaryFrameReadError::EmptySessionId);
        }
        if self.offset < 0 {
            return Err(BinaryFrameReadError::NegativeOffset {
                offset: self.offset,
            });
        }
        let payload_len = self.payload_length as usize;
        if payload_len > max_chunk_size {
            return Err(BinaryFrameReadError::PayloadTooLarge {
                actual: payload_len,
                max: max_chunk_size,
            });
        }
        Ok(())
    }

    /// Serialize the header into its fixed 32-byte wire form.
    pub fn encode(&self) -> [u8; BINARY_FRAME_HEADER_LEN] {
        let mut buf = [0u8; BINARY_FRAME_HEADER_LEN];
        buf[0] = self.version;
        buf[1] = self.kind.as_u8();
        // buf[2..4] remain zero (reserved)
        buf[4..20].copy_from_slice(self.session_id.as_bytes());
        buf[20..28].copy_from_slice(&self.offset.to_le_bytes());
        buf[28..32].copy_from_slice(&self.payload_length.to_le_bytes());
        buf
    }

    /// Parse and validate a 32-byte header slice without checking trailing payload bytes.
    pub fn decode(bytes: &[u8], max_chunk_size: usize) -> Result<Self, BinaryFrameReadError> {
        if bytes.len() < BINARY_FRAME_HEADER_LEN {
            return Err(BinaryFrameReadError::FrameTooShort {
                actual: bytes.len(),
            });
        }
        let version = bytes[0];
        if version != BINARY_FRAME_VERSION {
            return Err(BinaryFrameReadError::UnsupportedVersion { version });
        }
        let kind_raw = bytes[1];
        let kind = BinaryFrameKind::from_u8(kind_raw)
            .ok_or(BinaryFrameReadError::UnknownKind { kind: kind_raw })?;
        if bytes[2] != 0 || bytes[3] != 0 {
            return Err(BinaryFrameReadError::ReservedNotZero {
                byte0: bytes[2],
                byte1: bytes[3],
            });
        }
        let mut uuid_bytes = [0u8; 16];
        uuid_bytes.copy_from_slice(&bytes[4..20]);
        let session_id = Uuid::from_bytes(uuid_bytes);
        if session_id.is_nil() {
            return Err(BinaryFrameReadError::EmptySessionId);
        }
        let offset = i64::from_le_bytes(bytes[20..28].try_into().expect("8-byte slice"));
        if offset < 0 {
            return Err(BinaryFrameReadError::NegativeOffset { offset });
        }
        let payload_length = u32::from_le_bytes(bytes[28..32].try_into().expect("4-byte slice"));
        if payload_length as usize > max_chunk_size {
            return Err(BinaryFrameReadError::PayloadTooLarge {
                actual: payload_length as usize,
                max: max_chunk_size,
            });
        }
        Ok(Self {
            version,
            kind,
            session_id,
            offset,
            payload_length,
        })
    }
}

/// Encode a frame into a newly allocated byte vector using `max_chunk_size` validation.
pub fn encode_frame(
    kind: BinaryFrameKind,
    session_id: Uuid,
    offset: i64,
    payload: &[u8],
    max_chunk_size: usize,
) -> Result<Vec<u8>, BinaryFrameReadError> {
    if payload.len() > max_chunk_size {
        return Err(BinaryFrameReadError::PayloadTooLarge {
            actual: payload.len(),
            max: max_chunk_size,
        });
    }
    let payload_length =
        u32::try_from(payload.len()).map_err(|_| BinaryFrameReadError::PayloadTooLarge {
            actual: payload.len(),
            max: max_chunk_size,
        })?;
    let header = BinaryFrameHeader::new(kind, session_id, offset, payload_length);
    header.validate(max_chunk_size)?;

    let mut out = Vec::with_capacity(BINARY_FRAME_HEADER_LEN + payload.len());
    out.extend_from_slice(&header.encode());
    out.extend_from_slice(payload);
    Ok(out)
}

/// Decode a complete binary frame, borrowing its payload slice.
pub fn decode_frame(
    bytes: &[u8],
    max_chunk_size: usize,
) -> Result<BinaryFrameRef<'_>, BinaryFrameReadError> {
    let header = BinaryFrameHeader::decode(bytes, max_chunk_size)?;
    let payload = &bytes[BINARY_FRAME_HEADER_LEN..];
    let declared = header.payload_length as usize;
    if payload.len() != declared {
        return Err(BinaryFrameReadError::PayloadLengthMismatch {
            declared,
            actual: payload.len(),
        });
    }
    Ok(BinaryFrameRef { header, payload })
}

impl BinaryFrame {
    /// Convert a borrowed decoded frame into an owned [`BinaryFrame`].
    pub fn from_ref(frame: BinaryFrameRef<'_>) -> Self {
        Self {
            header: frame.header,
            payload: frame.payload.to_vec(),
        }
    }

    /// Encode this frame using `max_chunk_size` validation.
    pub fn encode(&self, max_chunk_size: usize) -> Result<Vec<u8>, BinaryFrameReadError> {
        encode_frame(
            self.header.kind,
            self.header.session_id,
            self.header.offset,
            &self.payload,
            max_chunk_size,
        )
    }

    /// Decode a complete frame into an owned [`BinaryFrame`].
    pub fn decode(bytes: &[u8], max_chunk_size: usize) -> Result<Self, BinaryFrameReadError> {
        decode_frame(bytes, max_chunk_size).map(Self::from_ref)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_uuid() -> Uuid {
        Uuid::parse_str("00112233-4455-6677-8899-aabbccddeeff").expect("valid uuid")
    }

    #[test]
    fn roundtrip_and_big_endian_uuid_layout() {
        let session_id = sample_uuid();
        let payload = b"hello mfp v2".to_vec();
        let encoded = encode_frame(
            BinaryFrameKind::UploadChunk,
            session_id,
            4096,
            &payload,
            DEFAULT_MAX_CHUNK_SIZE,
        )
        .expect("encode should succeed");

        assert_eq!(encoded[0], 1);
        assert_eq!(encoded[1], 1);
        assert_eq!(&encoded[2..4], &[0, 0]);
        assert_eq!(
            &encoded[4..20],
            &[
                0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd,
                0xee, 0xff
            ]
        );
        assert_eq!(&encoded[20..28], &4096i64.to_le_bytes());
        assert_eq!(&encoded[28..32], &(payload.len() as u32).to_le_bytes());
        assert_eq!(&encoded[32..], payload.as_slice());

        let decoded = decode_frame(&encoded, DEFAULT_MAX_CHUNK_SIZE).expect("decode should pass");
        assert_eq!(decoded.header.version, BINARY_FRAME_VERSION);
        assert_eq!(decoded.header.kind, BinaryFrameKind::UploadChunk);
        assert_eq!(decoded.header.session_id, session_id);
        assert_eq!(decoded.header.offset, 4096);
        assert_eq!(decoded.header.payload_length as usize, payload.len());
        assert_eq!(decoded.payload, payload.as_slice());
    }

    #[test]
    fn rejects_all_invalid_frame_variants() {
        let sid = sample_uuid();
        assert_eq!(
            decode_frame(&[0u8; 31], DEFAULT_MAX_CHUNK_SIZE),
            Err(BinaryFrameReadError::FrameTooShort { actual: 31 })
        );

        let mut bad = encode_frame(
            BinaryFrameKind::DownloadChunk,
            sid,
            0,
            b"abc",
            DEFAULT_MAX_CHUNK_SIZE,
        )
        .unwrap();

        let mut v = bad.clone();
        v[0] = 2;
        assert_eq!(
            decode_frame(&v, DEFAULT_MAX_CHUNK_SIZE),
            Err(BinaryFrameReadError::UnsupportedVersion { version: 2 })
        );

        let mut k = bad.clone();
        k[1] = 99;
        assert_eq!(
            decode_frame(&k, DEFAULT_MAX_CHUNK_SIZE),
            Err(BinaryFrameReadError::UnknownKind { kind: 99 })
        );

        let mut r = bad.clone();
        r[2] = 0x01;
        assert_eq!(
            decode_frame(&r, DEFAULT_MAX_CHUNK_SIZE),
            Err(BinaryFrameReadError::ReservedNotZero {
                byte0: 0x01,
                byte1: 0x00
            })
        );

        let mut z = bad.clone();
        z[4..20].fill(0);
        assert_eq!(
            decode_frame(&z, DEFAULT_MAX_CHUNK_SIZE),
            Err(BinaryFrameReadError::EmptySessionId)
        );

        let mut neg = bad.clone();
        neg[20..28].copy_from_slice(&(-1i64).to_le_bytes());
        assert_eq!(
            decode_frame(&neg, DEFAULT_MAX_CHUNK_SIZE),
            Err(BinaryFrameReadError::NegativeOffset { offset: -1 })
        );

        bad.pop();
        assert_eq!(
            decode_frame(&bad, DEFAULT_MAX_CHUNK_SIZE),
            Err(BinaryFrameReadError::PayloadLengthMismatch {
                declared: 3,
                actual: 2
            })
        );

        let too_large = encode_frame(BinaryFrameKind::ConsoleOutput, sid, 0, b"12345", 10).unwrap();
        assert_eq!(
            decode_frame(&too_large, 4),
            Err(BinaryFrameReadError::PayloadTooLarge { actual: 5, max: 4 })
        );
    }
}
