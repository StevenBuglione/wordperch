//! ZIP archives read exactly as `java.util.zip.ZipFile` (JDK 17.0.20) reads them, which every format the Kotlin
//! server reads from a zip (EPUB, KEPUB, FB2 in a zip, CBZ, and format sniffing) went through.
//!
//! What that means, and where a general zip crate would differ:
//! - only the central directory counts; names are UTF-8 whatever the flags say, and a name that isn't valid
//!   UTF-8 refuses the whole archive, as do an encrypted entry, a method other than stored or deflated, and
//!   ZIP64 extra fields of the wrong size;
//! - a zip after a stub (a self-extracting prefix) opens, with offsets relative to the zip or to the file;
//! - [`ZipFile::entry`] finds the *last* entry of a name, else the last `name/`;
//! - data is read from where the local header says it starts, for the compressed size the central directory
//!   gives; a stored entry cut short by the end of the file reads short, without an error;
//! - deflated data is inflated with one zero byte appended (what `ZipFile`'s inflater stream adds), and the CRC is
//!   never checked.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "a port of JVM arithmetic: Java's narrowing casts wrap and truncate exactly as `as` does"
)]

use std::fs::File;
use std::io;
use std::os::unix::fs::FileExt;
use std::path::Path;

const LOCHDR: u64 = 30;
const CENHDR: usize = 46;
const ENDHDR: usize = 22;
const ZIP64_LOCHDR: u64 = 20;
const ZIP64_ENDHDR: usize = 56;
const END_MAXLEN: u64 = 0xFFFF + ENDHDR as u64;
const READBLOCKSZ: i64 = 128;
const MAGIC32: u64 = 0xFFFF_FFFF;
const STORED: u16 = 0;
const DEFLATED: u16 = 8;

/// Why `ZipFile` refused an archive or an entry's data (a `ZipException` or another `IOException`).
#[derive(Debug, thiserror::Error)]
pub enum ZipError {
    #[error("{0}")]
    Format(&'static str),
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// One entry, as `ZipFile.getEntry` and `entries()` report it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    /// The uncompressed size the central directory gives (`ZipEntry.getSize`).
    pub size: u64,
    pub compressed_size: u64,
    pub method: u16,
    /// Where its central-directory record is, which is how its data is found.
    position: usize,
}

impl Entry {
    /// `ZipEntry.isDirectory`: the name ends with `/`.
    pub fn is_directory(&self) -> bool {
        self.name.ends_with('/')
    }
}

/// An open archive.
#[derive(Debug)]
pub struct ZipFile {
    file: File,
    /// Where the first local header is: non-zero when a stub comes before a zip whose offsets ignore it.
    locpos: u64,
    cen: Vec<u8>,
    entries: Vec<Entry>,
}

fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn u32_at(b: &[u8], at: usize) -> u64 {
    u64::from(u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]))
}

fn i64_at(b: &[u8], at: usize) -> i64 {
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&b[at..at + 8]);
    i64::from_le_bytes(bytes)
}

fn format(message: &'static str) -> ZipError {
    ZipError::Format(message)
}

/// The end record `findEND` settles on.
struct End {
    total: u64,
    cen_len: u64,
    cen_off: u64,
    record_at: u64,
}

/// `Source.readFullyAt`: as many of `len` bytes at `pos` as the file has, read a block at a time so that a size
/// the archive merely claims is never allocated up front.
fn read_at(file: &File, pos: i64, len: usize) -> io::Result<Vec<u8>> {
    let Ok(pos) = u64::try_from(pos) else {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "negative seek offset"));
    };
    let mut buf = Vec::new();
    let mut block = vec![0u8; len.min(1 << 16)];
    while buf.len() < len {
        let want = (len - buf.len()).min(block.len());
        match file.read_at(&mut block[..want], pos + buf.len() as u64)? {
            0 => break,
            n => buf.extend_from_slice(&block[..n]),
        }
    }
    Ok(buf)
}

fn signature(file: &File, pos: i64, expected: [u8; 4]) -> bool {
    read_at(file, pos, 4).is_ok_and(|b| b == expected)
}

impl ZipFile {
    /// `new ZipFile(file)`.
    pub fn open(path: &Path) -> Result<Self, ZipError> {
        let file = File::open(path)?;
        let length = file.metadata()?.len();
        if length == 0 {
            return Err(format("zip file is empty"));
        }
        let end = find_end(&file, length)?;
        let mut zip = Self {
            file,
            locpos: 0,
            cen: Vec::new(),
            entries: Vec::new(),
        };
        if end.record_at != 0 {
            zip.read_central_directory(&end)?;
        }
        Ok(zip)
    }

    fn read_central_directory(&mut self, end: &End) -> Result<(), ZipError> {
        if end.cen_len > end.record_at {
            return Err(format("invalid END header (bad central directory size)"));
        }
        let cen_pos = end.record_at - end.cen_len;
        self.locpos = cen_pos
            .checked_sub(end.cen_off)
            .ok_or(format("invalid END header (bad central directory offset)"))?;
        if end.cen_len + ENDHDR as u64 >= i32::MAX as u64 {
            return Err(format("invalid END header (central directory size too large)"));
        }
        let want = (end.cen_len + ENDHDR as u64) as usize;
        self.cen = read_at(&self.file, cen_pos as i64, want)?;
        if self.cen.len() != want {
            return Err(format("read CEN tables failed"));
        }
        let _ = end.total; // ZipFile counts the records itself when ENDTOT is wrong.
        let limit = self.cen.len() - ENDHDR;
        let mut pos = 0;
        while pos + CENHDR <= limit {
            let name_len = self.check_entry(pos)?;
            let entry = self.entry_at(pos, None);
            self.entries.push(entry);
            pos +=
                CENHDR + name_len + usize::from(u16_at(&self.cen, pos + 32)) + usize::from(u16_at(&self.cen, pos + 30));
        }
        if pos + ENDHDR != self.cen.len() {
            return Err(format("invalid CEN header (bad header size)"));
        }
        Ok(())
    }

    /// `checkAndAddEntry`: the checks that refuse the whole archive. Returns the name's length.
    fn check_entry(&self, pos: usize) -> Result<usize, ZipError> {
        let cen = &self.cen;
        if &cen[pos..pos + 4] != b"PK\x01\x02" {
            return Err(format("invalid CEN header (bad signature)"));
        }
        if u16_at(cen, pos + 8) & 1 != 0 {
            return Err(format("invalid CEN header (encrypted entry)"));
        }
        let method = u16_at(cen, pos + 10);
        if method != STORED && method != DEFLATED {
            return Err(format("invalid CEN header (bad compression method)"));
        }
        let name_len = usize::from(u16_at(cen, pos + 28));
        let name_at = pos + CENHDR;
        if name_at + name_len > cen.len() - ENDHDR {
            return Err(format("invalid CEN header (bad header size)"));
        }
        let extra_len = usize::from(u16_at(cen, pos + 30));
        if extra_len > 0 {
            self.check_extra(pos, name_at + name_len, extra_len)?;
        }
        if std::str::from_utf8(&cen[name_at..name_at + name_len]).is_err() {
            return Err(format("invalid CEN header (bad entry name)"));
        }
        Ok(name_len)
    }

    /// `checkExtraFields` and `checkZip64ExtraFieldValues`.
    fn check_extra(&self, pos: usize, start: usize, len: usize) -> Result<(), ZipError> {
        let cen = &self.cen;
        let end = start + len;
        if end > cen.len() {
            return Err(format("Invalid CEN header (extra data field size too long)"));
        }
        let mut at = start;
        while at + 4 <= end {
            let tag = u16_at(cen, at);
            let size = usize::from(u16_at(cen, at + 2));
            at += 4;
            if at + size > end {
                return Err(format("Invalid CEN header (invalid extra data field size)"));
            }
            if tag == 1 {
                let (csize, usize_) = (u32_at(cen, pos + 20), u32_at(cen, pos + 24));
                if size == 0 {
                    if csize == MAGIC32 || usize_ == MAGIC32 {
                        return Err(format("Invalid CEN header (invalid zip64 extra data field size)"));
                    }
                } else {
                    if ![8, 16, 24, 28].contains(&size) {
                        return Err(format("Invalid CEN header (invalid zip64 extra data field size)"));
                    }
                    if usize_ == MAGIC32 && i64_at(cen, at) < 0 {
                        return Err(format("Invalid zip64 extra block size value"));
                    }
                    if csize == MAGIC32 && size >= 16 && i64_at(cen, at + 8) < 0 {
                        return Err(format("Invalid zip64 extra block compressed size value"));
                    }
                }
            }
            at += size;
        }
        Ok(())
    }

    /// `getZipEntry`: the record at `pos`, named `name` (with a `/` added when the record's name has one) or by
    /// its own name, with sizes from a ZIP64 extra field as `ZipEntry.setExtra0` reads them.
    fn entry_at(&self, pos: usize, name: Option<&str>) -> Entry {
        let cen = &self.cen;
        let name_len = usize::from(u16_at(cen, pos + 28));
        let extra_len = usize::from(u16_at(cen, pos + 30));
        let raw = &cen[pos + CENHDR..pos + CENHDR + name_len];
        let own = String::from_utf8_lossy(raw).into_owned();
        let name = match name {
            Some(n) if name_len > 0 && !n.is_empty() && raw.ends_with(b"/") && !n.ends_with('/') => format!("{n}/"),
            Some(n) => n.to_owned(),
            None => own,
        };
        let mut size = u32_at(cen, pos + 24);
        let mut compressed_size = u32_at(cen, pos + 20);
        let extra = &cen[pos + CENHDR + name_len..pos + CENHDR + name_len + extra_len];
        let mut at = 0;
        while at + 4 < extra.len() {
            let (tag, sz) = (u16_at(extra, at), usize::from(u16_at(extra, at + 2)));
            at += 4;
            if at + sz > extra.len() {
                break;
            }
            if tag == 1 {
                if size == MAGIC32 {
                    if at + 8 > extra.len() {
                        break;
                    }
                    size = i64_at(extra, at) as u64;
                }
                if compressed_size == MAGIC32 {
                    if at + 16 > extra.len() {
                        break;
                    }
                    compressed_size = i64_at(extra, at + 8) as u64;
                }
                break;
            }
            at += sz;
        }
        Entry {
            name,
            size,
            compressed_size,
            method: u16_at(cen, pos + 10),
            position: pos,
        }
    }

    /// `entries()`: every entry in central-directory order.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// `getEntry(name)`: the last entry named `name`, else the last named `name/`.
    pub fn entry(&self, name: &str) -> Option<Entry> {
        let exact = self.entries.iter().rev().find(|e| self.raw_name(e) == name.as_bytes());
        let found = exact.or_else(|| {
            let slashed = format!("{name}/");
            self.entries
                .iter()
                .rev()
                .find(|e| self.raw_name(e) == slashed.as_bytes())
        })?;
        Some(self.entry_at(found.position, Some(name)))
    }

    fn raw_name(&self, entry: &Entry) -> &[u8] {
        let len = usize::from(u16_at(&self.cen, entry.position + 28));
        &self.cen[entry.position + CENHDR..entry.position + CENHDR + len]
    }

    /// `getInputStream(entry).readNBytes(limit)`: at most `limit` bytes of the entry's data.
    pub fn read(&self, entry: &Entry, limit: usize) -> Result<Vec<u8>, ZipError> {
        let (data_at, remaining) = self.data_span(entry.position)?;
        if entry.method == STORED {
            let take = usize::try_from(remaining).unwrap_or(usize::MAX).min(limit);
            return Ok(read_at(&self.file, data_at, take)?);
        }
        let mut source = Stored {
            file: &self.file,
            at: data_at,
            remaining,
        };
        inflate(&mut source, limit)
    }

    /// Where an entry's data starts (after its local header) and how many bytes it has (`ZipFileInputStream`).
    fn data_span(&self, pos: usize) -> Result<(i64, u64), ZipError> {
        let cen = &self.cen;
        let mut remaining = u32_at(cen, pos + 20);
        let mut size = u32_at(cen, pos + 24);
        let mut offset = u32_at(cen, pos + 42);
        if remaining == MAGIC32 || size == MAGIC32 || offset == MAGIC32 {
            let name_len = usize::from(u16_at(cen, pos + 28));
            let mut at = pos + CENHDR + name_len;
            let end = at + usize::from(u16_at(cen, pos + 30));
            while at + 4 < end {
                let (tag, mut sz) = (u16_at(cen, at), usize::from(u16_at(cen, at + 2)));
                at += 4;
                if at + sz > end {
                    break;
                }
                if tag == 1 {
                    for field in [&mut size, &mut remaining, &mut offset] {
                        if *field == MAGIC32 {
                            if sz < 8 || at + 8 > end {
                                break;
                            }
                            *field = i64_at(cen, at) as u64;
                            sz -= 8;
                            at += 8;
                        }
                    }
                    break;
                }
                at += sz;
            }
        }
        let local = (offset as i64).wrapping_add(self.locpos as i64);
        let header = read_at(&self.file, local, LOCHDR as usize)?;
        if header.len() != LOCHDR as usize {
            return Err(format("ZipFile error reading zip file"));
        }
        if &header[..4] != b"PK\x03\x04" {
            return Err(format("ZipFile invalid LOC header (bad signature)"));
        }
        let start = local + LOCHDR as i64 + i64::from(u16_at(&header, 26)) + i64::from(u16_at(&header, 28));
        Ok((start, remaining))
    }
}

/// `findEND`: the end record, searched backwards over the last 64 KiB in 128-byte blocks. One whose comment
/// length doesn't reach the end of the file is only taken when its central directory and first local header are
/// where it says. A ZIP64 end record, when its locator and values agree, replaces it.
fn find_end(file: &File, length: u64) -> Result<End, ZipError> {
    let length = length as i64;
    let min_hdr = (length - END_MAXLEN as i64).max(0);
    let min_pos = min_hdr - (READBLOCKSZ - ENDHDR as i64);
    let mut pos = length - READBLOCKSZ;
    while pos >= min_pos {
        let off = if pos < 0 { -pos } else { 0 };
        let mut block = vec![0u8; off as usize];
        let read = read_at(file, pos + off, (READBLOCKSZ - off) as usize)?;
        if read.len() != (READBLOCKSZ - off) as usize {
            return Err(format("zip END header not found"));
        }
        block.extend(read);
        for i in (0..=(READBLOCKSZ as usize - ENDHDR)).rev() {
            if &block[i..i + 4] != b"PK\x05\x06" {
                continue;
            }
            let record = &block[i..i + ENDHDR];
            let mut end = End {
                total: u64::from(u16_at(record, 10)),
                cen_len: u32_at(record, 12),
                cen_off: u32_at(record, 16),
                record_at: (pos + i as i64) as u64,
            };
            let comment = i64::from(u16_at(record, 20));
            if end.record_at as i64 + ENDHDR as i64 + comment != length {
                let cen_pos = end.record_at as i64 - end.cen_len as i64;
                let loc_pos = cen_pos - end.cen_off as i64;
                if cen_pos < 0
                    || loc_pos < 0
                    || !signature(file, cen_pos, *b"PK\x01\x02")
                    || !signature(file, loc_pos, *b"PK\x03\x04")
                {
                    continue;
                }
            }
            zip64_end(file, &mut end);
            return Ok(end);
        }
        pos -= READBLOCKSZ - ENDHDR as i64;
    }
    Err(format("zip END header not found"))
}

/// The ZIP64 end record, when a locator points at one that agrees with the plain end record.
fn zip64_end(file: &File, end: &mut End) {
    if end.record_at < ZIP64_LOCHDR {
        return;
    }
    let Ok(locator) = read_at(file, (end.record_at - ZIP64_LOCHDR) as i64, ZIP64_LOCHDR as usize) else {
        return;
    };
    if locator.len() != ZIP64_LOCHDR as usize || &locator[..4] != b"PK\x06\x07" {
        return;
    }
    let end64_pos = i64_at(&locator, 8);
    let Ok(record) = read_at(file, end64_pos, ZIP64_ENDHDR) else {
        return;
    };
    if record.len() != ZIP64_ENDHDR || &record[..4] != b"PK\x06\x06" {
        return;
    }
    let (cen_len, cen_off, total) = (
        i64_at(&record, 40) as u64,
        i64_at(&record, 48) as u64,
        i64_at(&record, 32) as u64,
    );
    if (cen_len != end.cen_len && end.cen_len != MAGIC32)
        || (cen_off != end.cen_off && end.cen_off != MAGIC32)
        || (total != end.total && end.total != 0xFFFF)
    {
        return;
    }
    *end = End {
        total,
        cen_len,
        cen_off,
        record_at: end64_pos as u64,
    };
}

/// An entry's compressed bytes, read a block at a time as the inflater asks for them.
struct Stored<'a> {
    file: &'a File,
    at: i64,
    remaining: u64,
}

impl Stored<'_> {
    /// The next block, empty at the end of the entry or of the file.
    fn next(&mut self) -> io::Result<Vec<u8>> {
        let want = usize::try_from(self.remaining.min(1 << 16)).unwrap_or(1 << 16);
        let block = read_at(self.file, self.at, want)?;
        self.at += block.len() as i64;
        self.remaining = if block.len() < want {
            0
        } else {
            self.remaining - block.len() as u64
        };
        Ok(block)
    }
}

/// Raw deflate as `ZipFile`'s inflater stream reads it: one zero byte after the data, at most `limit` bytes out,
/// an error for bad data or for data that ends before its last block does.
fn inflate(source: &mut Stored<'_>, limit: usize) -> Result<Vec<u8>, ZipError> {
    use flate2::{Decompress, FlushDecompress, Status};
    let mut inflater = Decompress::new(false);
    let mut out = Vec::new();
    let mut input: Vec<u8> = Vec::new();
    let mut used = 0;
    let mut ended = false;
    let mut buf = vec![0u8; 8192];
    while out.len() < limit {
        if used == input.len() {
            if ended {
                return Err(ZipError::Io(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "Unexpected end of ZLIB input stream",
                )));
            }
            input = source.next()?;
            if input.is_empty() {
                // The extra byte the inflater needs to finish a stream that ends exactly at the data's end.
                input = vec![0];
                ended = true;
            }
            used = 0;
        }
        let want = (limit - out.len()).min(buf.len());
        let (before_in, before_out) = (inflater.total_in(), inflater.total_out());
        let status = inflater
            .decompress(&input[used..], &mut buf[..want], FlushDecompress::None)
            .map_err(|_| format("invalid deflate data"))?;
        let consumed = usize::try_from(inflater.total_in() - before_in).unwrap_or(0);
        let produced = usize::try_from(inflater.total_out() - before_out).unwrap_or(0);
        used += consumed;
        out.extend_from_slice(&buf[..produced]);
        if status == Status::StreamEnd {
            break;
        }
        if consumed == 0 && produced == 0 && used < input.len() {
            return Err(format("invalid deflate data"));
        }
    }
    Ok(out)
}
