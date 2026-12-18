//! A minimal ustar reader and writer (Kotlin `sandbox/Tar.kt`): image build contexts, files staged for a task and
//! one file read back from a volume. Entries are regular files and folders only, never links, and times are zero,
//! so equal input gives equal bytes on both servers.

use crate::Refused;

/// One entry WordPerch writes. `bytes` is `None` for a folder.
#[derive(Clone, PartialEq, Eq)]
pub struct TarEntry {
    pub path: String,
    pub bytes: Option<Vec<u8>>,
    pub mode: u32,
    pub uid: u32,
    pub gid: u32,
}

impl std::fmt::Debug for TarEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "TarEntry({})", self.path)
    }
}

impl TarEntry {
    /// A file or folder owned by root. The path is relative, has no `..` and is under 100 bytes.
    pub fn new(path: &str, bytes: Option<Vec<u8>>, mode: u32) -> Result<Self, Refused> {
        Self::owned(path, bytes, mode, 0, 0)
    }

    pub fn owned(path: &str, bytes: Option<Vec<u8>>, mode: u32, uid: u32, gid: u32) -> Result<Self, Refused> {
        // Kotlin's `path.length < 100` counts UTF-16 units.
        let units = path.encode_utf16().count();
        if path.is_empty() || path.starts_with('/') || path.split('/').any(|p| p == "..") || units >= 100 {
            return Err(Refused::new("bad tar path"));
        }
        Ok(Self {
            path: path.to_owned(),
            bytes,
            mode,
            uid,
            gid,
        })
    }
}

/// One regular file read back from an engine's archive.
#[derive(Clone, PartialEq, Eq)]
pub struct TarFile {
    pub path: String,
    pub bytes: Vec<u8>,
}

impl std::fmt::Debug for TarFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Tar.File({})", self.path)
    }
}

fn text(header: &[u8], offset: usize, length: usize) -> String {
    let field = &header[offset..offset + length];
    let end = field.iter().position(|b| *b == 0).unwrap_or(length);
    String::from_utf8_lossy(&field[..end]).into_owned()
}

/// The regular files in `archive`, each at most `limit` bytes. Folders are skipped; a link, an extension header or
/// a file over the limit is refused rather than followed or cut.
pub fn read(archive: &[u8], limit: usize) -> Result<Vec<TarFile>, Refused> {
    let mut files = Vec::new();
    let mut at = 0usize;
    while at + 512 <= archive.len() {
        let header = &archive[at..at + 512];
        if header.iter().all(|b| *b == 0) {
            break;
        }
        let prefix = if text(header, 257, 5) == "ustar" {
            text(header, 345, 155)
        } else {
            String::new()
        };
        let name = [prefix, text(header, 0, 100)]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("/");
        let size = text(header, 124, 12);
        let size = size.trim();
        let size = u64::from_str_radix(if size.is_empty() { "0" } else { size }, 8)
            .map_err(|_| Refused::new("sandbox: a file read back was not a regular file"))?;
        let start = at + 512;
        let size = usize::try_from(size).unwrap_or(usize::MAX);
        match header[156] {
            b'0' | 0 => {
                if size > limit || start.saturating_add(size) > archive.len() {
                    return Err(Refused::new("sandbox: a file read back was too large"));
                }
                files.push(TarFile {
                    path: name,
                    bytes: archive[start..start + size].to_vec(),
                });
            }
            b'5' => {}
            _ => return Err(Refused::new("sandbox: a file read back was not a regular file")),
        }
        at = start.saturating_add(size.div_ceil(512).saturating_mul(512));
    }
    Ok(files)
}

fn field(header: &mut [u8], offset: usize, length: usize, value: &str) {
    let bytes = value.as_bytes();
    let n = bytes.len().min(length);
    header[offset..offset + n].copy_from_slice(&bytes[..n]);
}

fn octal(header: &mut [u8], offset: usize, length: usize, value: u64) {
    field(header, offset, length, &format!("{value:0width$o}", width = length - 1));
}

/// The archive's bytes: one header per entry, padded data, and two empty blocks.
pub fn write(entries: &[TarEntry]) -> Vec<u8> {
    let mut out = Vec::new();
    for entry in entries {
        let mut header = [0u8; 512];
        let directory = entry.bytes.is_none();
        let name = if directory {
            format!("{}/", entry.path.trim_end_matches('/'))
        } else {
            entry.path.clone()
        };
        field(&mut header, 0, 100, &name);
        octal(&mut header, 100, 8, u64::from(entry.mode & 0xfff));
        octal(&mut header, 108, 8, u64::from(entry.uid));
        octal(&mut header, 116, 8, u64::from(entry.gid));
        octal(&mut header, 124, 12, entry.bytes.as_ref().map_or(0, |b| b.len() as u64));
        octal(&mut header, 136, 12, 0);
        header[156] = if directory { b'5' } else { b'0' };
        field(&mut header, 257, 6, "ustar");
        field(&mut header, 263, 2, "00");
        header[148..156].fill(b' ');
        let sum: u32 = header.iter().map(|b| u32::from(*b)).sum();
        field(&mut header, 148, 7, &format!("{sum:06o}\0"));
        out.extend_from_slice(&header);
        if let Some(data) = &entry.bytes {
            out.extend_from_slice(data);
            out.resize(out.len() + (512 - data.len() % 512) % 512, 0);
        }
    }
    out.resize(out.len() + 1024, 0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_written_archive_reads_back_and_refuses_links() {
        let entries = [
            TarEntry::new("bin", None, 0o755).unwrap(),
            TarEntry::new("bin/sh", Some(b"#!".repeat(300)), 0o755).unwrap(),
        ];
        let bytes = write(&entries);
        assert_eq!(bytes.len(), 512 + 512 + 1024 + 1024);
        let files = read(&bytes, 1 << 20).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].path, "bin/sh");
        assert_eq!(files[0].bytes.len(), 600);
        assert!(read(&bytes, 10).is_err());
        let mut link = bytes.clone();
        link[512 + 156] = b'2';
        assert!(read(&link, 1 << 20).is_err());
        assert!(TarEntry::new("../x", None, 0).is_err());
        assert!(TarEntry::new("/x", None, 0).is_err());
    }

    #[test]
    fn the_header_matches_kotlins_layout() {
        let bytes = write(&[TarEntry::new("a", Some(b"hi".to_vec()), 0o644).unwrap()]);
        assert_eq!(&bytes[100..108], b"0000644\0");
        assert_eq!(&bytes[124..136], b"00000000002\0");
        assert_eq!(&bytes[257..263], b"ustar\0");
        assert_eq!(&bytes[263..265], b"00");
        let sum: u32 = bytes[..512]
            .iter()
            .enumerate()
            .map(|(i, b)| if (148..156).contains(&i) { 32 } else { u32::from(*b) })
            .sum();
        assert_eq!(&bytes[148..155], format!("{sum:06o}\0").as_bytes());
    }
}
