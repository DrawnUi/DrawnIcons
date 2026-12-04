//! Just enough ZIP to take icons out of an icon pack download: the central directory, and the
//! files stored as they are or deflated (what every ZIP tool writes).

/// Every file in `zip` with its bytes (folders and files this cannot read are left out), or
/// `None` when it is not a ZIP.
pub fn files(zip: &[u8]) -> Option<Vec<(String, Vec<u8>)>> {
    // The end record sits in the last 22 bytes plus a comment of up to 64 KB.
    let from = zip.len().saturating_sub(22 + 0xffff);
    let end = (from..=zip.len().checked_sub(22)?).rev().find(|&i| u32le(zip, i) == Some(0x0605_4b50))?;
    let count = u16le(zip, end + 10)? as usize;
    let mut at = u32le(zip, end + 16)? as usize;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        if u32le(zip, at)? != 0x0201_4b50 {
            return None;
        }
        let name_length = u16le(zip, at + 28)? as usize;
        let name = String::from_utf8_lossy(zip.get(at + 46..at + 46 + name_length)?).into_owned();
        let (method, compressed, size, local) = (u16le(zip, at + 10)?, u32le(zip, at + 20)? as usize, u32le(zip, at + 24)? as usize, u32le(zip, at + 42)? as usize);
        at += 46 + name_length + u16le(zip, at + 30)? as usize + u16le(zip, at + 32)? as usize;
        if name.ends_with('/') {
            continue;
        }
        if let Some(bytes) = read(zip, local, method, compressed).filter(|b| b.len() == size) {
            out.push((name, bytes));
        }
    }
    Some(out)
}

fn read(zip: &[u8], local: usize, method: u16, compressed: usize) -> Option<Vec<u8>> {
    if u32le(zip, local)? != 0x0403_4b50 {
        return None;
    }
    let start = local + 30 + u16le(zip, local + 26)? as usize + u16le(zip, local + 28)? as usize;
    let data = zip.get(start..start.checked_add(compressed)?)?;
    match method {
        0 => Some(data.to_vec()),
        8 => miniz_oxide::inflate::decompress_to_vec(data).ok(),
        _ => None,
    }
}

fn u16le(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32le(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    /// A ZIP with one stored file and one deflated file, as `zip` writes them.
    #[test]
    fn reads_stored_and_deflated_files() {
        let svg = b"<svg xmlns='http://www.w3.org/2000/svg'/>".repeat(4);
        let deflated = miniz_oxide::deflate::compress_to_vec(&svg, 6);
        let mut zip = Vec::new();
        let mut central = Vec::new();
        for (name, method, data) in [("a.svg", 0u16, svg.clone()), ("icons/b.svg", 8, deflated)] {
            let local = zip.len() as u32;
            zip.extend(b"PK\x03\x04\x14\0\0\0");
            zip.extend(method.to_le_bytes());
            zip.extend([0u8; 8]);
            zip.extend((data.len() as u32).to_le_bytes());
            zip.extend((svg.len() as u32).to_le_bytes());
            zip.extend((name.len() as u16).to_le_bytes());
            zip.extend([0, 0]);
            zip.extend(name.as_bytes());
            zip.extend(&data);
            central.extend(b"PK\x01\x02\x14\0\x14\0\0\0");
            central.extend(method.to_le_bytes());
            central.extend([0u8; 8]);
            central.extend((data.len() as u32).to_le_bytes());
            central.extend((svg.len() as u32).to_le_bytes());
            central.extend((name.len() as u16).to_le_bytes());
            central.extend([0u8; 12]);
            central.extend(local.to_le_bytes());
            central.extend(name.as_bytes());
        }
        let at = zip.len() as u32;
        zip.extend(&central);
        zip.extend(b"PK\x05\x06\0\0\0\0\x02\0\x02\0");
        zip.extend((central.len() as u32).to_le_bytes());
        zip.extend(at.to_le_bytes());
        zip.extend([0, 0]);
        let files = super::files(&zip).expect("a zip");
        assert_eq!(files.len(), 2);
        assert_eq!(files[0], ("a.svg".to_owned(), svg.clone()));
        assert_eq!(files[1], ("icons/b.svg".to_owned(), svg));
    }
}
