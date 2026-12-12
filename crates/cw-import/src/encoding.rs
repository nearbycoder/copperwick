//! Text encoding detection and decoding: UTF-8 (with or without BOM), UTF-16 LE/BE (with BOM, or
//! BOM-less detected from NUL byte patterns) and a Windows-1252 fallback.

use std::borrow::Cow;

use crate::{ImportError, TextEncoding};

/// Windows-1252 code points for bytes 0x80–0x9F. The five undefined bytes map to the matching C1
/// control characters, as browsers do.
const CP1252_HIGH: [char; 32] = [
    '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}', '\u{02C6}',
    '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{008D}', '\u{017D}', '\u{008F}', '\u{0090}', '\u{2018}',
    '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}', '\u{02DC}', '\u{2122}', '\u{0161}',
    '\u{203A}', '\u{0153}', '\u{009D}', '\u{017E}', '\u{0178}',
];

/// Detect the encoding of `bytes`.
#[cfg(test)]
pub(crate) fn detect(bytes: &[u8]) -> TextEncoding {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return TextEncoding::Utf8Bom;
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return TextEncoding::Utf16Le;
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return TextEncoding::Utf16Be;
    }
    if let Some(enc) = sniff_utf16(bytes) {
        return enc;
    }
    if std::str::from_utf8(bytes).is_ok() { TextEncoding::Utf8 } else { TextEncoding::Windows1252 }
}

/// BOM-less UTF-16: mostly-ASCII text has a NUL in every other byte.
fn sniff_utf16(bytes: &[u8]) -> Option<TextEncoding> {
    let sample = &bytes[..bytes.len().min(8192)];
    let pairs = sample.len() / 2;
    if pairs < 2 {
        return None;
    }
    let (mut even_nul, mut odd_nul) = (0usize, 0usize);
    for pair in sample.as_chunks::<2>().0 {
        if pair[0] == 0 {
            even_nul += 1;
        }
        if pair[1] == 0 {
            odd_nul += 1;
        }
    }
    let high = pairs * 2 / 5; // 40 %
    let low = pairs / 20; // 5 %
    if odd_nul >= high && even_nul <= low {
        Some(TextEncoding::Utf16Le)
    } else if even_nul >= high && odd_nul <= low {
        Some(TextEncoding::Utf16Be)
    } else {
        None
    }
}

/// Decode with a known encoding, borrowing `bytes` directly when valid UTF-8. Never fails: invalid
/// sequences become U+FFFD. A leading BOM is removed.
pub(crate) fn decode<'a>(bytes: &'a [u8], encoding: TextEncoding) -> Cow<'a, str> {
    match encoding {
        TextEncoding::Utf8 | TextEncoding::Utf8Bom => {
            let body = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
            String::from_utf8_lossy(body)
        }
        TextEncoding::Utf16Le => Cow::Owned(decode_utf16(bytes.strip_prefix(&[0xFF, 0xFE]).unwrap_or(bytes), true)),
        TextEncoding::Utf16Be => Cow::Owned(decode_utf16(bytes.strip_prefix(&[0xFE, 0xFF]).unwrap_or(bytes), false)),
        TextEncoding::Windows1252 => {
            let mut out = String::with_capacity(bytes.len());
            for &b in bytes {
                out.push(cp1252_char(b));
            }
            Cow::Owned(out)
        }
    }
}

#[inline]
fn cp1252_char(b: u8) -> char {
    match b {
        0x80..=0x9F => CP1252_HIGH[usize::from(b - 0x80)],
        _ => char::from(b),
    }
}

fn decode_utf16(bytes: &[u8], little_endian: bool) -> String {
    let chunks = bytes.as_chunks::<2>().0;
    let units = chunks
        .iter()
        .map(|p| if little_endian { u16::from_le_bytes([p[0], p[1]]) } else { u16::from_be_bytes([p[0], p[1]]) });
    let mut out = String::with_capacity(chunks.len());
    for r in char::decode_utf16(units) {
        out.push(r.unwrap_or(char::REPLACEMENT_CHARACTER));
    }
    if out.starts_with('\u{FEFF}') {
        out.remove(0);
    }
    out
}

/// Detect and decode in a single UTF-8 pass. Fails only when the result is clearly binary data.
pub(crate) fn detect_and_decode<'a>(bytes: &'a [u8]) -> Result<(Cow<'a, str>, TextEncoding), ImportError> {
    let (text, encoding) = if let Some(body) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        (String::from_utf8_lossy(body), TextEncoding::Utf8Bom)
    } else if bytes.starts_with(&[0xFF, 0xFE]) {
        (decode(bytes, TextEncoding::Utf16Le), TextEncoding::Utf16Le)
    } else if bytes.starts_with(&[0xFE, 0xFF]) {
        (decode(bytes, TextEncoding::Utf16Be), TextEncoding::Utf16Be)
    } else if let Some(enc) = sniff_utf16(bytes) {
        (decode(bytes, enc), enc)
    } else {
        match std::str::from_utf8(bytes) {
            Ok(s) => (Cow::Borrowed(s), TextEncoding::Utf8),
            Err(_) => (decode(bytes, TextEncoding::Windows1252), TextEncoding::Windows1252),
        }
    };
    if looks_binary(&text) {
        return Err(ImportError::UnknownFormat);
    }
    Ok((text, encoding))
}

/// Too many control characters or replacement characters for a text export.
fn looks_binary(text: &str) -> bool {
    if text.is_ascii() {
        let sample = &text.as_bytes()[..text.len().min(65_536)];
        let bad =
            sample.iter().filter(|&&b| (b < b' ' && !matches!(b, b'\t' | b'\n' | b'\r' | 0x0c)) || b == 0x7f).count();
        return !sample.is_empty() && bad * 50 > sample.len();
    }
    let mut total = 0usize;
    let mut bad = 0usize;
    for c in text.chars().take(65_536) {
        total += 1;
        let control = (c < ' ' && !matches!(c, '\t' | '\n' | '\r' | '\x0c')) || c == '\u{7f}';
        if control || c == char::REPLACEMENT_CHARACTER {
            bad += 1;
        }
    }
    total > 0 && bad * 50 > total // more than 2 %
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16le(s: &str, bom: bool) -> Vec<u8> {
        let mut out = if bom { vec![0xFF, 0xFE] } else { vec![] };
        for u in s.encode_utf16() {
            out.extend_from_slice(&u.to_le_bytes());
        }
        out
    }

    #[test]
    fn utf8_and_bom() {
        assert_eq!(detect("Date,Amount\n".as_bytes()), TextEncoding::Utf8);
        let mut b = vec![0xEF, 0xBB, 0xBF];
        b.extend_from_slice("Datum;Betrag".as_bytes());
        assert_eq!(detect(&b), TextEncoding::Utf8Bom);
        assert_eq!(decode(&b, TextEncoding::Utf8Bom), "Datum;Betrag");
    }

    #[test]
    fn utf16_with_and_without_bom() {
        let text = "Date\tDescription\tAmount\r\n05/10/2026\tCafé\t-3.50\r\n";
        let with = utf16le(text, true);
        assert_eq!(detect(&with), TextEncoding::Utf16Le);
        assert_eq!(decode(&with, TextEncoding::Utf16Le), text);
        let without = utf16le(text, false);
        assert_eq!(detect(&without), TextEncoding::Utf16Le);
        assert_eq!(decode(&without, TextEncoding::Utf16Le), text);
        let be: Vec<u8> = [0xFE, 0xFF].into_iter().chain(text.encode_utf16().flat_map(|u| u.to_be_bytes())).collect();
        assert_eq!(detect(&be), TextEncoding::Utf16Be);
        assert_eq!(decode(&be, TextEncoding::Utf16Be), text);
        // An odd trailing byte (truncated file) is dropped, not a panic.
        let mut odd = with.clone();
        odd.push(0x41);
        assert_eq!(decode(&odd, TextEncoding::Utf16Le), text);
    }

    #[test]
    fn windows_1252_fallback() {
        let bytes = b"Empf\xe4nger;Betrag \x80;Caf\xe9;\x93quoted\x94";
        assert_eq!(detect(bytes), TextEncoding::Windows1252);
        assert_eq!(decode(bytes, TextEncoding::Windows1252), "Empfänger;Betrag €;Café;\u{201c}quoted\u{201d}");
        assert_eq!(decode(b"\xa3 12.00", TextEncoding::Windows1252), "£ 12.00");
    }

    #[test]
    fn binary_is_rejected() {
        let junk: Vec<u8> = (0..400u32).map(|i| (i * 7 % 32) as u8).collect();
        assert_eq!(detect_and_decode(&junk), Err(ImportError::UnknownFormat));
        assert!(detect_and_decode(b"a,b\n1,2\n").is_ok());
    }
}
