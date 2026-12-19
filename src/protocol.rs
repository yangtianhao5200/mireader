//! MRT1 frame protocol and path validation shared with the companion.

pub const HEADER: usize = 24;
pub const FRAME_MAX: usize = 480;
pub const PAYLOAD_MAX: usize = FRAME_MAX - HEADER;
pub const BEGIN_FIXED: usize = 8;
pub const MAX_FILE: u32 = 16 * 1024 * 1024;

pub const HELLO: u8 = 1;
pub const BEGIN: u8 = 2;
pub const DATA: u8 = 3;
pub const END: u8 = 4;
pub const ABORT: u8 = 5;
pub const ACK: u8 = 0x80;

pub const STATUS_OK: u8 = 0;
pub const STATUS_FORMAT: u8 = 1;
pub const STATUS_PATH: u8 = 2;
pub const STATUS_OFFSET: u8 = 3;
pub const STATUS_SIZE: u8 = 4;
pub const STATUS_CRC: u8 = 5;
pub const STATUS_IO: u8 = 6;
pub const STATUS_BUSY: u8 = 7;

#[derive(Copy, Clone, Debug)]
pub struct Frame<'a> {
    pub kind: u8,
    pub flags: u8,
    pub session: u32,
    pub offset: u32,
    pub payload: &'a [u8],
}

pub fn crc32(mut crc: u32, data: &[u8]) -> u32 {
    crc = !crc;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

pub fn decode(data: &[u8]) -> Result<Frame<'_>, u8> {
    if data.len() < HEADER || &data[..4] != b"MRT1" {
        return Err(STATUS_FORMAT);
    }
    let header_size = u16::from_le_bytes([data[6], data[7]]);
    let payload_len = usize::from(u16::from_le_bytes([data[16], data[17]]));
    if header_size != HEADER as u16
        || payload_len > PAYLOAD_MAX
        || data.len() != HEADER + payload_len
    {
        return Err(STATUS_FORMAT);
    }
    let expected = u32::from_le_bytes([data[20], data[21], data[22], data[23]]);
    let actual = crc32(crc32(0, &data[..20]), &data[24..]);
    if actual != expected {
        return Err(STATUS_CRC);
    }
    Ok(Frame {
        kind: data[4],
        flags: data[5],
        session: u32::from_le_bytes([data[8], data[9], data[10], data[11]]),
        offset: u32::from_le_bytes([data[12], data[13], data[14], data[15]]),
        payload: &data[24..],
    })
}

pub fn encode(
    kind: u8,
    flags: u8,
    session: u32,
    offset: u32,
    payload: &[u8],
    out: &mut [u8],
) -> Result<usize, i32> {
    if payload.len() > PAYLOAD_MAX || out.len() < HEADER + payload.len() {
        return Err(-22);
    }
    let total = HEADER + payload.len();
    out[..4].copy_from_slice(b"MRT1");
    out[4] = kind;
    out[5] = flags;
    out[6..8].copy_from_slice(&(HEADER as u16).to_le_bytes());
    out[8..12].copy_from_slice(&session.to_le_bytes());
    out[12..16].copy_from_slice(&offset.to_le_bytes());
    out[16..18].copy_from_slice(&(payload.len() as u16).to_le_bytes());
    out[18] = 0;
    out[19] = 0;
    out[24..24 + payload.len()].copy_from_slice(payload);
    let crc = crc32(crc32(0, &out[..20]), &out[24..total]);
    out[20..24].copy_from_slice(&crc.to_le_bytes());
    Ok(total)
}

pub fn ack(status: u8, session: u32, offset: u32, out: &mut [u8]) -> Result<usize, i32> {
    let mut body = [0u8; 8];
    body[0] = status;
    body[4..8].copy_from_slice(&offset.to_le_bytes());
    encode(ACK, 0, session, offset, &body, out)
}

pub fn valid_path(path: &str) -> Result<usize, u8> {
    let b = path.as_bytes();
    if b.is_empty()
        || b.len() > 255
        || b[0] == b'/'
        || b[0] == b'\\'
        || b.iter().any(|&c| c < 0x20 || c == b'\\' || c == b':')
    {
        return Err(STATUS_PATH);
    }
    for segment in path.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(STATUS_PATH);
        }
    }
    if !crate::text::is_txt(path) {
        return Err(STATUS_PATH);
    }
    Ok(b.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_and_roundtrip_match_companion() {
        assert_eq!(crc32(0, b"123456789"), 0xcbf4_3926);
        let mut out = [0u8; FRAME_MAX];
        let n = encode(DATA, 0, 7, 456, b"abc", &mut out).unwrap();
        assert_eq!(n, 27);
        let f = decode(&out[..n]).unwrap();
        assert_eq!((f.kind, f.session, f.offset, f.payload), (DATA, 7, 456, &b"abc"[..]));
        out[n - 1] ^= 1;
        assert_eq!(decode(&out[..n]).unwrap_err(), STATUS_CRC);
        let n = ack(0, 9, 1024, &mut out).unwrap();
        assert_eq!(n, 32);
        assert_eq!(decode(&out[..n]).unwrap().kind, ACK);
    }

    #[test]
    fn paths_are_confined_to_txt() {
        assert!(valid_path("科幻/三体.txt").is_ok());
        assert_eq!(valid_path("../x.txt").unwrap_err(), STATUS_PATH);
        assert_eq!(valid_path("/x.txt").unwrap_err(), STATUS_PATH);
        assert_eq!(valid_path("a//x.txt").unwrap_err(), STATUS_PATH);
        assert_eq!(valid_path("x.epub").unwrap_err(), STATUS_PATH);
        assert!(valid_path("x.TXT").is_ok());
    }
}
