use std::fmt::Write as _;
use std::io::{Cursor, Read, Write};

use zip::result::ZipResult;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    })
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
