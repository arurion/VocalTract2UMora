// SPDX-License-Identifier: GPL-3.0-or-later
//! A minimal ZIP writer (stored, no compression), enough to bundle WAV files and oto.ini.

fn crc_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    for n in 0..256u32 {
        let mut c = n;
        for _ in 0..8 { c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 }; }
        t[n as usize] = c;
    }
    t
}

pub fn crc32(data: &[u8]) -> u32 {
    let t = crc_table();
    let mut c = 0xFFFF_FFFFu32;
    for &b in data { c = t[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8); }
    c ^ 0xFFFF_FFFF
}

// 2026-01-01 00:00:00 in DOS date / time format.
const DOS_DATE: u16 = ((2026 - 1980) << 9) | (1 << 5) | 1;
const DOS_TIME: u16 = 0;
const UTF8_FLAG: u16 = 0x0800;

/// Byte length of the local file header for `name` (before file data).
pub fn local_header_len(name: &str) -> usize { 30 + name.len() }

/// Byte length of one central directory record for `name`.
pub fn central_entry_len(name: &str) -> usize { 46 + name.len() }

/// Byte length of the end-of-central-directory record.
pub const EOCD_LEN: usize = 22;

fn push_local_header(out: &mut Vec<u8>, name: &str, size: u32, crc: u32) {
    let n = name.as_bytes();
    out.extend(0x0403_4b50u32.to_le_bytes());
    out.extend(20u16.to_le_bytes());
    out.extend(UTF8_FLAG.to_le_bytes());
    out.extend(0u16.to_le_bytes()); // stored
    out.extend(DOS_TIME.to_le_bytes());
    out.extend(DOS_DATE.to_le_bytes());
    out.extend(crc.to_le_bytes());
    out.extend(size.to_le_bytes());
    out.extend(size.to_le_bytes());
    out.extend((n.len() as u16).to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out.extend_from_slice(n);
}

fn push_central_entry(central: &mut Vec<u8>, name: &str, size: u32, crc: u32, offset: u32) {
    let n = name.as_bytes();
    central.extend(0x0201_4b50u32.to_le_bytes());
    central.extend(20u16.to_le_bytes()); // made by
    central.extend(20u16.to_le_bytes()); // needed
    central.extend(UTF8_FLAG.to_le_bytes());
    central.extend(0u16.to_le_bytes());
    central.extend(DOS_TIME.to_le_bytes());
    central.extend(DOS_DATE.to_le_bytes());
    central.extend(crc.to_le_bytes());
    central.extend(size.to_le_bytes());
    central.extend(size.to_le_bytes());
    central.extend((n.len() as u16).to_le_bytes());
    central.extend(0u16.to_le_bytes()); // extra
    central.extend(0u16.to_le_bytes()); // comment
    central.extend(0u16.to_le_bytes()); // disk
    central.extend(0u16.to_le_bytes()); // internal attrs
    central.extend(0u32.to_le_bytes()); // external attrs
    central.extend(offset.to_le_bytes());
    central.extend_from_slice(n);
}

fn push_eocd(out: &mut Vec<u8>, count: u16, cd_size: u32, cd_offset: u32) {
    out.extend(0x0605_4b50u32.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend(cd_size.to_le_bytes());
    out.extend(cd_offset.to_le_bytes());
    out.extend(0u16.to_le_bytes());
}

/// Builds a standalone local file header for streaming assembly (e.g. browser `Blob` parts).
pub fn local_file_header(name: &str, size: u32, crc: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(local_header_len(name));
    push_local_header(&mut out, name, size, crc);
    out
}

/// Builds the central directory + EOCD from `(name, size, crc32, local_header_offset)` entries
/// when file data is concatenated externally (e.g. `Blob` parts in order).
pub fn central_directory_and_eocd(entries: &[(String, u32, u32, u32)], cd_offset: u32) -> Vec<u8> {
    let cd_len: usize = entries.iter().map(|(n, _, _, _)| central_entry_len(n)).sum();
    let mut out = Vec::with_capacity(cd_len + EOCD_LEN);
    for (name, size, crc, offset) in entries {
        push_central_entry(&mut out, name, *size, *crc, *offset);
    }
    push_eocd(&mut out, entries.len() as u16, cd_len as u32, cd_offset);
    out
}

pub struct ZipWriter {
    out: Vec<u8>,
    central: Vec<u8>,
    count: u16,
}

impl Default for ZipWriter {
    fn default() -> Self { ZipWriter { out: vec![], central: vec![], count: 0 } }
}

impl ZipWriter {
    pub fn new() -> Self { Self::default() }

    /// Allocates output buffers with known final capacities to avoid `Vec` growth reallocations.
    pub fn with_capacity(out_bytes: usize, central_bytes: usize) -> Self {
        ZipWriter { out: Vec::with_capacity(out_bytes), central: Vec::with_capacity(central_bytes), count: 0 }
    }

    /// Adds a file. File names are written as UTF-8.
    pub fn add(&mut self, name: &str, data: &[u8]) {
        let crc = crc32(data);
        let offset = self.out.len() as u32;
        let size = data.len() as u32;
        push_local_header(&mut self.out, name, size, crc);
        self.out.extend_from_slice(data);
        push_central_entry(&mut self.central, name, size, crc, offset);
        self.count += 1;
    }

    pub fn finish(mut self) -> Vec<u8> {
        let cd_offset = self.out.len() as u32;
        let cd_size = self.central.len() as u32;
        self.out.reserve_exact(self.central.len() + EOCD_LEN);
        self.out.extend_from_slice(&self.central);
        push_eocd(&mut self.out, self.count, cd_size, cd_offset);
        self.out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_matches_the_standard_check_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn writes_a_readable_archive() {
        let mut z = ZipWriter::new();
        z.add("a.txt", b"hello");
        z.add("dir/b.bin", &[1, 2, 3, 4]);
        let bytes = z.finish();
        assert_eq!(&bytes[0..4], b"PK\x03\x04");
        // End of central directory: two entries.
        let e = bytes.len() - 22;
        assert_eq!(&bytes[e..e + 4], b"PK\x05\x06");
        assert_eq!(u16::from_le_bytes([bytes[e + 10], bytes[e + 11]]), 2);
        // The first local header points at the data we stored.
        assert_eq!(&bytes[30 + 5..30 + 5 + 5], b"hello");
        assert_eq!(u32::from_le_bytes([bytes[14], bytes[15], bytes[16], bytes[17]]), crc32(b"hello"));
    }

    #[test]
    fn streaming_headers_and_central_dir_match_zip_writer_byte_for_byte() {
        let files: &[(&str, &[u8])] = &[("001_ka.wav", b"RIFFdata123"), ("oto.ini", b"001_ka.wav=a,0,1,2,3,4\r\n")];
        let mut z = ZipWriter::new();
        for (name, data) in files { z.add(name, data); }
        let expected = z.finish();

        let mut streamed = Vec::new();
        let mut dir = Vec::new();
        for (name, data) in files {
            let offset = streamed.len() as u32;
            let crc = crc32(data);
            let size = data.len() as u32;
            streamed.extend_from_slice(&local_file_header(name, size, crc));
            streamed.extend_from_slice(data);
            dir.push(((*name).to_string(), size, crc, offset));
        }
        let cd_offset = streamed.len() as u32;
        streamed.extend_from_slice(&central_directory_and_eocd(&dir, cd_offset));
        assert_eq!(streamed, expected);
    }
}
