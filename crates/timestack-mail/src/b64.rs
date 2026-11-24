//! Base64 (standard and URL alphabets) for Gmail's raw messages and Graph's
//! MIME uploads.

const STD: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Standard base64 with padding.
#[must_use]
pub fn encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], chunk.get(1).copied().unwrap_or(0), chunk.get(2).copied().unwrap_or(0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(STD[usize::try_from((n >> (18 - 6 * i)) & 63).unwrap_or(0)]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// URL-safe base64 without padding (Gmail's `raw`).
#[must_use]
pub fn encode_url(data: &[u8]) -> String {
    encode(data).trim_end_matches('=').replace('+', "-").replace('/', "_")
}

/// Either alphabet, with or without padding; line breaks are skipped.
#[must_use]
pub fn decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let mut acc: u32 = 0;
    let mut bits = 0;
    for c in text.bytes().filter(|c| !matches!(c, b'=' | b'\r' | b'\n' | b' ')) {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(u8::try_from((acc >> bits) & 0xFF).unwrap_or(0));
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        assert_eq!(encode(b"foobar"), "Zm9vYmFy", "standard");
        assert_eq!(encode(b"fo"), "Zm8=", "padding");
        assert_eq!(encode_url(&[0xfb, 0xff]), "-_8", "url alphabet");
        for s in [&b""[..], b"a", b"ab", b"abc", b"hello world!"] {
            assert_eq!(decode(&encode(s)).unwrap(), s, "standard round trip");
            assert_eq!(decode(&encode_url(s)).unwrap(), s, "url round trip");
        }
    }
}
