//! Settings files of the original program: an INI text, usually encoded.

use std::collections::HashMap;

/// The text of a file, encoded or plain. Nothing when it is cut off or is something else.
/// The encodings are described in docs/stage-0/file-formats.md.
pub(crate) fn decode(bytes: &[u8]) -> Option<String> {
    let plain = decode_new(bytes)
        .or_else(|| decode_old(bytes))
        .or_else(|| bytes.starts_with(b"[").then(|| bytes.to_vec()))?;
    let plain = plain.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&plain);
    Some(std::str::from_utf8(plain).map_or_else(|_| decode_cp1251(plain), str::to_owned))
}

/// 8 header bytes, length, data.
fn decode_new(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut key = 0xC1_u8;
    let mut header = [0_u8; 8];
    for (plain, byte) in header.iter_mut().zip(bytes.get(..8)?) {
        *plain = byte ^ key;
        key = key.wrapping_add(*plain);
    }
    let length = u32::from_le_bytes(bytes.get(8..12)?.try_into().ok()?) as usize;
    let data = bytes.get(12..12_usize.checked_add(length)?)?;
    if !matches!(header[3], 2 | 3) {
        return None;
    }
    Some(unmask(data, key, header[0].wrapping_add(0x9E)))
}

/// 12 digits, then data. The key makes an extra step every 5000 bytes.
fn decode_old(bytes: &[u8]) -> Option<Vec<u8>> {
    let digits = unmask(bytes.get(..12)?, 0xC1, 0x4C);
    if !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let mut key = digits.iter().fold(0xF3_u8, |k, d| k.wrapping_mul(*d));
    let mut plain = Vec::with_capacity(bytes.len() - 12);
    for part in bytes[12..].chunks(5000) {
        plain.extend(unmask(part, key, 0x9E));
        let steps = part.len() as u8;
        key = key.wrapping_add(0x9E_u8.wrapping_mul(steps.wrapping_add(1)));
    }
    Some(plain)
}

fn unmask(data: &[u8], mut key: u8, step: u8) -> Vec<u8> {
    data.iter()
        .map(|byte| {
            let plain = byte ^ key;
            key = key.wrapping_add(step);
            plain
        })
        .collect()
}

pub(crate) fn decode_cp1251(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|&b| match b {
            0..=0x7F => char::from(b),
            0xC0..=0xFF => char::from_u32(0x410 + u32::from(b) - 0xC0).unwrap_or('?'),
            0xA8 => 'Ё',
            0xB8 => 'ё',
            0xB0 => '°',
            0xAB => '«',
            0xBB => '»',
            0xB9 => '№',
            0x96 => '–',
            0x97 => '—',
            _ => '?',
        })
        .collect()
}

/// Sections and keys in any case. Of two equal names the first one counts, as in Sotis.
pub(crate) struct Ini(HashMap<String, HashMap<String, String>>);

impl Ini {
    pub fn parse(text: &str) -> Self {
        let mut sections: HashMap<String, HashMap<String, String>> = HashMap::new();
        let mut current = String::new();
        for line in text.lines() {
            if let Some(name) = line.trim().strip_prefix('[') {
                current = name.trim_end_matches(']').to_lowercase();
            } else if let Some((key, value)) = line.split_once('=') {
                sections
                    .entry(current.clone())
                    .or_default()
                    .entry(key.trim().to_lowercase())
                    .or_insert_with(|| value.trim().to_owned());
            }
        }
        Self(sections)
    }

    pub fn sections(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    /// Names of the keys that have a value, in lower case.
    pub fn keys(&self, section: &str) -> impl Iterator<Item = &str> {
        let keys = self.0.get(&section.to_lowercase()).into_iter().flatten();
        keys.filter(|(_, v)| !v.is_empty()).map(|(k, _)| k.as_str())
    }

    /// Sotis does not write empty values, so an empty one is the same as none.
    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        let value = self
            .0
            .get(&section.to_lowercase())?
            .get(&key.to_lowercase())?;
        (!value.is_empty()).then_some(value.as_str())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn encode_ini(text: &str) -> Vec<u8> {
        let header = [0x29_u8, 0xC4, 0x55, 0x02, 0, 0, 0, 0];
        let mut key = 0xC1_u8;
        let mut out = Vec::new();
        for plain in header {
            out.push(plain ^ key);
            key = key.wrapping_add(plain);
        }
        out.extend((text.len() as u32).to_le_bytes());
        out.extend(unmask(text.as_bytes(), key, header[0].wrapping_add(0x9E)));
        out
    }

    #[test]
    fn reads_every_encoding() {
        let text = format!("[MAIN]\r\nИмя=Проба\r\nx={}\r\n", "7".repeat(6000));
        assert_eq!(decode(&encode_ini(&text)).unwrap(), text);
        assert_eq!(decode(text.as_bytes()).unwrap(), text);
        assert_eq!(decode(b"[A]\n\xCF\xF0=\xB9").unwrap(), "[A]\nПр=№");

        let digits = b"123456789012";
        let mut key = digits.iter().fold(0xF3_u8, |k, d| k.wrapping_mul(*d));
        let mut old = unmask(digits, 0xC1, 0x4C);
        for (i, byte) in text.bytes().enumerate() {
            old.push(byte ^ key);
            key = key.wrapping_add(0x9E);
            if (i + 1) % 5000 == 0 {
                key = key.wrapping_add(0x9E);
            }
        }
        assert_eq!(decode(&old).unwrap(), text);

        let whole = encode_ini(&text);
        assert!(decode(&whole[..whole.len() - 1]).is_none());
        assert!(decode(b"").is_none() && decode(b"{\"format\":1}").is_none());
    }
}
