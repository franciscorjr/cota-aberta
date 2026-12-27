use std::fmt::Write as _;
use std::io::{Cursor, Read, Write};

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use zip::result::ZipResult;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    })
}

/// A code for a text, which only the key of the site makes and nobody can turn back into it.
pub fn secret_code(text: &str) -> laravel::Result<String> {
    let config = laravel::config();
    let key = config
        .app
        .key
        .as_deref()
        .ok_or_else(|| laravel::Error::msg("APP_KEY is not set"))?;

    Ok(code(key, text))
}

fn code(key: &str, text: &str) -> String {
    let mut code = Hmac::<Sha256>::new_from_slice(key.as_bytes()).expect("a key of any size is valid");
    code.update(text.as_bytes());

    hex(&code.finalize().into_bytes())
}

/// Encodes a value of a URL's query string.
pub fn encode(value: &str) -> String {
    value.bytes().fold(String::new(), |mut encoded, byte| {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            let _ = write!(encoded, "%{byte:02X}");
        }
        encoded
    })
}

/// Compresses into the gzip format (RFC 1952). A ZIP entry holds the same compressed data, so only
/// the header and the trailer differ. Equal contents give equal files.
pub fn gzip(content: &[u8]) -> ZipResult<Vec<u8>> {
    const HEADER: [u8; 10] = [0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 255];

    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    zip.start_file("content", options)?;
    zip.write_all(content)?;
    let mut zip = ZipArchive::new(zip.finish()?)?;
    let mut entry = zip.by_index_raw(0)?;
    let crc32 = entry.crc32();

    let mut gzip = HEADER.to_vec();
    entry.read_to_end(&mut gzip)?;
    gzip.extend(crc32.to_le_bytes());
    gzip.extend((content.len() as u32).to_le_bytes());

    Ok(gzip)
}

/// The process's peak resident memory, which only Linux reports here.
pub fn peak_memory() -> Option<String> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;

    status
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))
        .map(|peak| peak.trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_depends_on_the_text_and_on_the_key() {
        let same = code("chave", "mcp|2026-12-26|192.0.2.1");

        assert_eq!(same, code("chave", "mcp|2026-12-26|192.0.2.1"));
        for other in [
            code("chave", "mcp|2026-12-27|192.0.2.1"),
            code("chave", "mcp|2026-12-26|192.0.2.2"),
            code("outra", "mcp|2026-12-26|192.0.2.1"),
        ] {
            assert_ne!(same, other);
        }
    }
}
