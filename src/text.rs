//! UTF-8 text chunking for the reader and small pure text helpers.

pub const PAGE_MAX: usize = 1024;
pub const READ_MAX: usize = 4096;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Chunk {
    pub start: usize,
    pub end: usize,
    pub output_len: usize,
}

fn decode(input: &[u8], at: usize) -> Option<(u32, usize)> {
    if at >= input.len() {
        return None;
    }
    let a = input[at];
    if a < 0x80 {
        return Some((u32::from(a), 1));
    }
    if (0xc2..=0xdf).contains(&a) && at + 2 <= input.len() && (input[at + 1] & 0xc0) == 0x80 {
        let cp = (u32::from(a & 0x1f) << 6) | u32::from(input[at + 1] & 0x3f);
        return Some((cp, 2));
    }
    if (0xe0..=0xef).contains(&a)
        && at + 3 <= input.len()
        && (input[at + 1] & 0xc0) == 0x80
        && (input[at + 2] & 0xc0) == 0x80
    {
        let b = input[at + 1];
        if (a == 0xe0 && b < 0xa0) || (a == 0xed && b >= 0xa0) {
            return None;
        }
        let cp = (u32::from(a & 15) << 12)
            | (u32::from(b & 63) << 6)
            | u32::from(input[at + 2] & 63);
        return Some((cp, 3));
    }
    if (0xf0..=0xf4).contains(&a)
        && at + 4 <= input.len()
        && (input[at + 1] & 0xc0) == 0x80
        && (input[at + 2] & 0xc0) == 0x80
        && (input[at + 3] & 0xc0) == 0x80
    {
        let b = input[at + 1];
        if (a == 0xf0 && b < 0x90) || (a == 0xf4 && b >= 0x90) {
            return None;
        }
        let cp = (u32::from(a & 7) << 18)
            | (u32::from(b & 63) << 12)
            | (u32::from(input[at + 2] & 63) << 6)
            | u32::from(input[at + 3] & 63);
        return Some((cp, 4));
    }
    None
}

/// Extracts one valid UTF-8 chunk. CRLF becomes LF, tabs become one space,
/// a BOM at offset 0 is skipped, and code points are never split.
pub fn chunk_page(
    input: &[u8],
    offset: usize,
    input_is_final: bool,
    output: &mut [u8],
) -> Result<Chunk, i32> {
    if offset > input.len() || output.is_empty() {
        return Err(-22);
    }
    let mut i = offset;
    let mut out = 0usize;
    if offset == 0 && input.len() >= 3 && input[0] == 0xef && input[1] == 0xbb && input[2] == 0xbf {
        i = 3;
    }
    while i < input.len() {
        let Some((cp, n)) = decode(input, i) else {
            if !input_is_final && input.len() - i < 4 {
                break;
            }
            return Err(-84);
        };
        if cp == 0 || (cp < 0x20 && cp != '\n' as u32 && cp != '\r' as u32 && cp != '\t' as u32) {
            // Skip stray control characters instead of rejecting the book.
            i += n;
            continue;
        }
        if cp == '\r' as u32 {
            if i + 1 >= input.len() && !input_is_final {
                break;
            }
            if out + 1 >= output.len() {
                break;
            }
            output[out] = b'\n';
            out += 1;
            i += if i + 1 < input.len() && input[i + 1] == b'\n' { 2 } else { 1 };
            continue;
        }
        if cp == '\n' as u32 {
            if out + 1 >= output.len() {
                break;
            }
            output[out] = b'\n';
            out += 1;
            i += n;
            continue;
        }
        if cp == '\t' as u32 {
            if out + 1 >= output.len() {
                break;
            }
            output[out] = b' ';
            out += 1;
            i += n;
            continue;
        }
        if out + n >= output.len() {
            break;
        }
        output[out..out + n].copy_from_slice(&input[i..i + n]);
        out += n;
        i += n;
    }
    output[out] = 0;
    let chunk = Chunk { start: offset, end: i, output_len: out };
    if out == 0 && i < input.len() {
        return Err(-28);
    }
    Ok(chunk)
}

pub fn fnv1a(bytes: &[u8]) -> u32 {
    let mut h = 2_166_136_261u32;
    for b in bytes {
        h ^= u32::from(*b);
        h = h.wrapping_mul(16_777_619);
    }
    h
}

pub fn is_txt(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() >= 4
        && b[b.len() - 4] == b'.'
        && matches!(b[b.len() - 3], b't' | b'T')
        && matches!(b[b.len() - 2], b'x' | b'X')
        && matches!(b[b.len() - 1], b't' | b'T')
}

/// Conservative height estimate for a wrapped native label. The Aeris label
/// is rendered by LVGL; this only sizes the scroll child generously enough.
pub fn wrapped_height(text: &str, width: i32, font_px: i32, line_height: i32) -> i32 {
    let advance = (font_px / 2).max(1) + 1;
    let columns = (width / advance).max(1) as usize;
    let mut lines = 1i32;
    let mut col = 0usize;
    for b in text.as_bytes() {
        if *b == b'\n' {
            lines += 1;
            col = 0;
        } else if (*b & 0xc0) != 0x80 {
            col += if *b < 0x80 { 1 } else { 2 };
            if col > columns {
                lines += 1;
                col = 1;
            }
        }
    }
    lines * line_height
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_utf8_without_splitting_and_normalizes() {
        let mut out = [0u8; PAGE_MAX];
        let ascii = vec![b'a'; 1500];
        let a = chunk_page(&ascii, 0, true, &mut out).unwrap();
        assert_eq!((a.end, a.output_len), (1023, 1023));
        let b = chunk_page(&ascii, a.end, true, &mut out).unwrap();
        assert_eq!((b.end, b.output_len), (1500, 477));

        let cjk = "中".repeat(400);
        let mut joined = String::new();
        let mut at = 0usize;
        while at < cjk.len() {
            let p = chunk_page(cjk.as_bytes(), at, true, &mut out).unwrap();
            assert_eq!(p.output_len % 3, 0);
            joined.push_str(core::str::from_utf8(&out[..p.output_len]).unwrap());
            at = p.end;
        }
        assert_eq!(joined, cjk);

        let bom = "\u{feff}第一行\r\n第二行\tX".as_bytes();
        let p = chunk_page(bom, 0, true, &mut out).unwrap();
        assert_eq!(core::str::from_utf8(&out[..p.output_len]).unwrap(), "第一行\n第二行 X");

        let controls = "A\u{000c}B\u{001b}C".as_bytes();
        let p = chunk_page(controls, 0, true, &mut out).unwrap();
        assert_eq!(core::str::from_utf8(&out[..p.output_len]).unwrap(), "ABC");
    }

    #[test]
    fn rejects_invalid_encoding_and_truncated_tail() {
        let mut out = [0u8; PAGE_MAX];
        let bad = [0xe4, 0xb8];
        assert_eq!(chunk_page(&bad, 0, true, &mut out), Err(-84));
        assert_eq!(chunk_page(&bad, 0, false, &mut out), Err(-28));
        assert!(is_txt("A.TXT") && !is_txt("a.epub"));
    }
}
