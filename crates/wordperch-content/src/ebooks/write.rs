//! The converted EPUB's zip (`Ebooks.zip`): the mimetype first and stored, every other file deflated, all dated
//! 1980-01-01. The file is a cache, so its bytes need not be the JDK's; [`crate::zip::ZipFile`] reads it as
//! `java.util.zip.ZipFile` reads Kotlin's.

use std::collections::HashSet;
use std::io::Write;

use flate2::Compression;
use flate2::write::DeflateEncoder;

use super::Failure;

/// DOS date 1980-01-01 (time 00:00).
const DOS_DATE: u16 = 1 << 5 | 1;

struct Written {
    name: Vec<u8>,
    method: u16,
    crc: u32,
    compressed: u32,
    size: u32,
    offset: u32,
}

fn u32_of(n: usize) -> Result<u32, Failure> {
    u32::try_from(n).map_err(|_| Failure::Io("the converted book is over 4 GiB".into()))
}

/// The archive of `entries`, in order. Two entries of one name fail, as `ZipOutputStream` refuses the second.
pub(crate) fn zip(entries: &[(String, Vec<u8>)]) -> Result<Vec<u8>, Failure> {
    let mut out = Vec::new();
    let mut written = Vec::with_capacity(entries.len());
    let mut names = HashSet::new();
    for (name, data) in entries {
        if !names.insert(name.as_str()) {
            return Err(Failure::Io(format!("duplicate entry: {name}")));
        }
        let stored = name == "mimetype";
        let body = if stored {
            data.clone()
        } else {
            let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
            encoder.write_all(data).map_err(|e| Failure::Io(e.to_string()))?;
            encoder.finish().map_err(|e| Failure::Io(e.to_string()))?
        };
        let mut crc = flate2::Crc::new();
        crc.update(data);
        let entry = Written {
            name: name.as_bytes().to_vec(),
            method: if stored { 0 } else { 8 },
            crc: crc.sum(),
            compressed: u32_of(body.len())?,
            size: u32_of(data.len())?,
            offset: u32_of(out.len())?,
        };
        header(&mut out, &entry, false)?;
        out.extend_from_slice(&body);
        written.push(entry);
    }
    let directory = u32_of(out.len())?;
    for entry in &written {
        header(&mut out, entry, true)?;
    }
    let count = u16::try_from(written.len()).map_err(|_| Failure::Io("too many entries".into()))?;
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&(u32_of(out.len())? - directory - 12).to_le_bytes());
    out.extend_from_slice(&directory.to_le_bytes());
    out.extend_from_slice(&[0; 2]);
    Ok(out)
}

/// A local header, or with `central` a central-directory record.
fn header(out: &mut Vec<u8>, entry: &Written, central: bool) -> Result<(), Failure> {
    let utf8 = if entry.name.is_ascii() { 0u16 } else { 1 << 11 };
    let name_len = u16::try_from(entry.name.len()).map_err(|_| Failure::Io("name too long".into()))?;
    if central {
        out.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
    } else {
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
    }
    out.extend_from_slice(&20u16.to_le_bytes());
    out.extend_from_slice(&utf8.to_le_bytes());
    out.extend_from_slice(&entry.method.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&DOS_DATE.to_le_bytes());
    out.extend_from_slice(&entry.crc.to_le_bytes());
    out.extend_from_slice(&entry.compressed.to_le_bytes());
    out.extend_from_slice(&entry.size.to_le_bytes());
    out.extend_from_slice(&name_len.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    if central {
        // Comment length, disk, internal and external attributes, the local header's offset.
        out.extend_from_slice(&[0; 10]);
        out.extend_from_slice(&entry.offset.to_le_bytes());
    }
    out.extend_from_slice(&entry.name);
    Ok(())
}
