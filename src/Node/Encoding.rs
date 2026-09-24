// Node string encodings shared by the Buffer FFIs.
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EncodingKind {
    Ascii,
    Utf8,
    Utf16Le,
    Ucs2,
    Base64,
    Base64Url,
    Latin1,
    Binary,
    Hex,
}

/// Node accepts encoding names case-insensitively; `setEncoding` stores the
/// PureScript `show` output (`"UTF16LE"`, `"UCS2"`, ...).
pub fn purust_encoding_from_name(name: &str) -> EncodingKind {
    match name.to_ascii_lowercase().as_str() {
        "ascii" => EncodingKind::Ascii,
        "utf8" => EncodingKind::Utf8,
        "utf16le" => EncodingKind::Utf16Le,
        "ucs2" => EncodingKind::Ucs2,
        "base64" => EncodingKind::Base64,
        "base64url" => EncodingKind::Base64Url,
        "latin1" => EncodingKind::Latin1,
        "binary" => EncodingKind::Binary,
        "hex" => EncodingKind::Hex,
        _ => EncodingKind::Utf8,
    }
}

pub fn purust_encoding_from_adt(encoding: &crate::Encoding) -> EncodingKind {
    match encoding {
        crate::Encoding::ASCII => EncodingKind::Ascii,
        crate::Encoding::UTF8 => EncodingKind::Utf8,
        crate::Encoding::UTF16LE => EncodingKind::Utf16Le,
        crate::Encoding::UCS2 => EncodingKind::Ucs2,
        crate::Encoding::Base64 => EncodingKind::Base64,
        crate::Encoding::Base64Url => EncodingKind::Base64Url,
        crate::Encoding::Latin1 => EncodingKind::Latin1,
        crate::Encoding::Binary => EncodingKind::Binary,
        crate::Encoding::Hex => EncodingKind::Hex,
    }
}

const BASE64_STANDARD: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const BASE64_URL: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn base64_encode(bytes: &[u8], url: bool) -> String {
    let alphabet = if url { BASE64_URL } else { BASE64_STANDARD };
    let mut encoded = String::new();
    for chunk in bytes.chunks(3) {
        let first = chunk[0] as u32;
        let second = *chunk.get(1).unwrap_or(&0) as u32;
        let third = *chunk.get(2).unwrap_or(&0) as u32;
        let combined = (first << 16) | (second << 8) | third;
        encoded.push(alphabet[((combined >> 18) & 63) as usize] as char);
        encoded.push(alphabet[((combined >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            encoded.push(alphabet[((combined >> 6) & 63) as usize] as char);
        } else if !url {
            encoded.push('=');
        }
        if chunk.len() > 2 {
            encoded.push(alphabet[(combined & 63) as usize] as char);
        } else if !url {
            encoded.push('=');
        }
    }
    encoded
}

fn base64_decode(value: &str) -> Vec<u8> {
    let mut decoded = Vec::new();
    let mut buffer = 0u32;
    let mut bits = 0u32;
    for byte in value.bytes() {
        let digit = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            // Padding and any invalid character are ignored, like Node.
            _ => continue,
        } as u32;
        buffer = (buffer << 6) | digit;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            decoded.push((buffer >> bits) as u8);
        }
    }
    decoded
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn hex_decode(value: &str) -> Vec<u8> {
    let digits: Vec<u8> = value.bytes().collect();
    let mut decoded = Vec::new();
    let mut index = 0;
    while index + 1 < digits.len() {
        match (hex_digit(digits[index]), hex_digit(digits[index + 1])) {
            (Some(high), Some(low)) => decoded.push((high << 4) | low),
            // Node stops at the first invalid pair.
            _ => break,
        }
        index += 2;
    }
    decoded
}

pub fn purust_encoding_byte_length(encoding: EncodingKind, value: &str) -> i64 {
    match encoding {
        // One byte per UTF-16 code unit.
        EncodingKind::Ascii | EncodingKind::Latin1 | EncodingKind::Binary => {
            purust_string_to_utf16(value).len() as i64
        }
        EncodingKind::Utf8 => purust_string_to_utf8_lossy(value).len() as i64,
        EncodingKind::Utf16Le | EncodingKind::Ucs2 => purust_string_to_utf16(value).len() as i64 * 2,
        EncodingKind::Hex => hex_decode(value).len() as i64,
        EncodingKind::Base64 | EncodingKind::Base64Url => base64_decode(value).len() as i64,
    }
}

pub fn purust_encoding_encode(encoding: EncodingKind, value: &str) -> Vec<u8> {
    match encoding {
        EncodingKind::Utf8 => purust_string_to_utf8_lossy(value).into_bytes(),
        EncodingKind::Utf16Le | EncodingKind::Ucs2 => {
            let mut bytes = Vec::new();
            for unit in purust_string_to_utf16(value) {
                bytes.extend_from_slice(&unit.to_le_bytes());
            }
            bytes
        }
        // Node truncates each UTF-16 code unit to one byte when writing.
        EncodingKind::Ascii | EncodingKind::Latin1 | EncodingKind::Binary => purust_string_to_utf16(value)
            .into_iter()
            .map(|unit| unit as u8)
            .collect(),
        EncodingKind::Hex => {
            let mut encoded = String::with_capacity(value.len());
            for byte in value.bytes() {
                encoded.push_str(&format!("{:02x}", byte));
            }
            encoded.into_bytes()
        }
        EncodingKind::Base64 => base64_encode(&purust_string_to_utf16_bytes(value), false).into_bytes(),
        EncodingKind::Base64Url => {
            base64_encode(&purust_string_to_utf16_bytes(value), true).into_bytes()
        }
    }
}

// A Node string encodes to UTF-8 bytes before base64/hex conversion.
fn purust_string_to_utf16_bytes(value: &str) -> Vec<u8> {
    purust_string_to_utf8_lossy(value).into_bytes()
}

pub fn purust_encoding_decode(encoding: EncodingKind, bytes: &[u8]) -> String {
    match encoding {
        EncodingKind::Utf8 => {
            purust_string_from_utf8(&std::string::String::from_utf8_lossy(bytes))
        }
        EncodingKind::Utf16Le | EncodingKind::Ucs2 => {
            let units: Vec<u16> = bytes
                .chunks_exact(2)
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .collect();
            purust_string_from_utf16(&units)
        }
        // Node clears the high bit when decoding `ascii`.
        EncodingKind::Ascii => {
            let units: Vec<u16> = bytes.iter().map(|byte| (byte & 0x7f) as u16).collect();
            purust_string_from_utf16(&units)
        }
        EncodingKind::Latin1 | EncodingKind::Binary => {
            let units: Vec<u16> = bytes.iter().map(|byte| *byte as u16).collect();
            purust_string_from_utf16(&units)
        }
        EncodingKind::Hex => {
            let mut text = String::with_capacity(bytes.len() * 2);
            for byte in bytes {
                text.push_str(&format!("{:02x}", byte));
            }
            purust_string_from_utf8(&text)
        }
        EncodingKind::Base64 => purust_string_from_utf8(&base64_encode(bytes, false)),
        EncodingKind::Base64Url => purust_string_from_utf8(&base64_encode(bytes, true)),
    }
}

pub fn Node_Encoding_byteLengthImpl() -> crate::UnknownType {
    crate::Value::Func2(purust_core::Func2::Shared(Rc::new(|value, encoding| {
        let value = value.unwrap_string();
        let encoding = purust_encoding_from_name(&encoding.unwrap_string());
        crate::mk_int(purust_encoding_byte_length(encoding, &value))
    })))
}
