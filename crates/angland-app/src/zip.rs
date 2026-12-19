//! A zip file of files stored as they are, for a browser to download several files as one.
//!
//! No compression: the fonts are already compressed, and the code is small.

/// The checksum a zip entry carries (CRC-32, as zip and PNG use).
fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn le16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn le32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

/// A zip of `files` (path inside the zip, contents). `None` if there are too many, or one is too
/// big, for the basic zip format.
pub(crate) fn stored(files: &[(String, Vec<u8>)]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut directory = Vec::new();
    for (name, data) in files {
        let offset = u32::try_from(out.len()).ok()?;
        let size = u32::try_from(data.len()).ok()?;
        let name_len = u16::try_from(name.len()).ok()?;
        let crc = crc32(data);
        // The local header, then the file.
        le32(&mut out, 0x0403_4B50);
        le16(&mut out, 20); // version needed
        le16(&mut out, 0x0800); // names are UTF-8
        le16(&mut out, 0); // stored
        le16(&mut out, 0); // time
        le16(&mut out, 0x21); // date: 1980-01-01
        le32(&mut out, crc);
        le32(&mut out, size);
        le32(&mut out, size);
        le16(&mut out, name_len);
        le16(&mut out, 0);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);
        // Its entry in the directory at the end.
        le32(&mut directory, 0x0201_4B50);
        le16(&mut directory, 20); // made by
        le16(&mut directory, 20); // version needed
        le16(&mut directory, 0x0800);
        le16(&mut directory, 0);
        le16(&mut directory, 0);
        le16(&mut directory, 0x21);
        le32(&mut directory, crc);
        le32(&mut directory, size);
        le32(&mut directory, size);
        le16(&mut directory, name_len);
        le16(&mut directory, 0); // extra
        le16(&mut directory, 0); // comment
        le16(&mut directory, 0); // disk
        le16(&mut directory, 0); // internal attributes
        le32(&mut directory, 0); // external attributes
        le32(&mut directory, offset);
        directory.extend_from_slice(name.as_bytes());
    }
    let count = u16::try_from(files.len()).ok()?;
    let start = u32::try_from(out.len()).ok()?;
    let length = u32::try_from(directory.len()).ok()?;
    out.extend_from_slice(&directory);
    le32(&mut out, 0x0605_4B50);
    le16(&mut out, 0);
    le16(&mut out, 0);
    le16(&mut out, count);
    le16(&mut out, count);
    le32(&mut out, length);
    le32(&mut out, start);
    le16(&mut out, 0);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u16_at(b: &[u8], i: usize) -> usize {
        usize::from(u16::from_le_bytes([b[i], b[i + 1]]))
    }

    fn u32_at(b: &[u8], i: usize) -> usize {
        u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize
    }

    #[test]
    fn the_checksum_is_the_standard_one() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn a_zip_can_be_read_back_through_its_directory() {
        let files = vec![
            ("ui.rs".to_owned(), b"// code".to_vec()),
            ("fonts/Inter.ttf".to_owned(), vec![0, 1, 0, 0, 255, 254]),
            ("empty".to_owned(), Vec::new()),
        ];
        let zip = stored(&files).unwrap();
        // The end record says where the directory is and how many entries it has.
        let end = zip.len() - 22;
        assert_eq!(u32_at(&zip, end), 0x0605_4B50);
        assert_eq!(u16_at(&zip, end + 10), 3);
        let (length, start) = (u32_at(&zip, end + 12), u32_at(&zip, end + 16));
        assert_eq!(start + length, end);

        let mut at = start;
        for (name, data) in &files {
            assert_eq!(u32_at(&zip, at), 0x0201_4B50);
            let (crc, size, name_len) = (
                u32_at(&zip, at + 16),
                u32_at(&zip, at + 24),
                u16_at(&zip, at + 28),
            );
            let offset = u32_at(&zip, at + 42);
            assert_eq!(&zip[at + 46..at + 46 + name_len], name.as_bytes());
            assert_eq!(size, data.len());
            assert_eq!(crc, crc32(data) as usize);
            // The file itself, where the directory says.
            assert_eq!(u32_at(&zip, offset), 0x0403_4B50);
            let body = offset + 30 + u16_at(&zip, offset + 26) + u16_at(&zip, offset + 28);
            assert_eq!(&zip[body..body + size], data.as_slice());
            at += 46 + name_len;
        }
    }
}
