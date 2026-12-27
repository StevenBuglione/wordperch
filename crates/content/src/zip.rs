mod held;

use std::fs::File;
use std::io;
use std::ops::Range;
use std::os::unix::fs::FileExt;
use std::path::Path;
use std::sync::OnceLock;

pub(crate) use held::directory;
use wordperch_core::numeric::Wrap;

const LOCHDR: usize = 30;
const LOCHDR_I64: i64 = 30;
const CENHDR: usize = 46;
const ENDHDR: usize = 22;
const ENDHDR_U64: u64 = 22;
const ENDHDR_I64: i64 = 22;
const ZIP64_LOCHDR: usize = 20;
const ZIP64_LOCHDR_U64: u64 = 20;
const ZIP64_ENDHDR: usize = 56;
const END_MAXLEN: i64 = 0xFFFF + ENDHDR_I64;
const READBLOCKSZ: i64 = 128;
const MAGIC32: u64 = 0xFFFF_FFFF;
const STORED: u16 = 0;
const DEFLATED: u16 = 8;

#[derive(Debug, thiserror::Error)]
pub enum ZipError {
    #[error("{0}")]
    Format(&'static str),
    #[error(transparent)]
    Io(#[from] io::Error),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub size: u64,
    pub compressed_size: u64,
    pub method: u16,
    position: usize,
}

impl Entry {
    pub fn is_directory(&self) -> bool {
        self.name.ends_with('/')
    }
}

#[derive(Debug)]
pub struct ZipFile {
    file: File,
    locpos: u64,
    cen: Vec<u8>,
    entries: Vec<Entry>,
    held: Option<Vec<Range<u64>>>,
    missing: OnceLock<Range<u64>>,
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    b.get(at..)?.first_chunk().map(|bytes| u16::from_le_bytes(*bytes))
}

fn u32_at(b: &[u8], at: usize) -> Option<u64> {
    b.get(at..)?
        .first_chunk()
        .map(|bytes| u64::from(u32::from_le_bytes(*bytes)))
}

fn i64_at(b: &[u8], at: usize) -> Option<i64> {
    b.get(at..)?.first_chunk().map(|bytes| i64::from_le_bytes(*bytes))
}

fn format(message: &'static str) -> ZipError {
    ZipError::Format(message)
}

fn cen_u16(cen: &[u8], at: usize) -> Result<u16, ZipError> {
    u16_at(cen, at).ok_or(format("invalid CEN header (bad header size)"))
}

fn cen_u32(cen: &[u8], at: usize) -> Result<u64, ZipError> {
    u32_at(cen, at).ok_or(format("invalid CEN header (bad header size)"))
}

fn cen_i64(cen: &[u8], at: usize) -> Result<i64, ZipError> {
    i64_at(cen, at).ok_or(format("invalid CEN header (bad header size)"))
}

fn to_u64(n: usize) -> io::Result<u64> {
    u64::try_from(n).map_err(io::Error::other)
}

struct End {
    total: u64,
    cen_len: u64,
    cen_off: u64,
    record_at: u64,
}

fn read_at(file: &File, pos: i64, len: usize) -> io::Result<Vec<u8>> {
    let Ok(pos) = u64::try_from(pos) else {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "negative seek offset"));
    };
    let mut buf = Vec::new();
    let mut block = vec![0u8; len.min(1 << 16)];
    while buf.len() < len {
        let want = (len - buf.len()).min(block.len());
        let Some(chunk) = block.get_mut(..want) else {
            break;
        };
        match file.read_at(chunk, pos + to_u64(buf.len())?)? {
            0 => break,
            n => buf.extend_from_slice(chunk.get(..n).unwrap_or_default()),
        }
    }
    Ok(buf)
}

fn signature(file: &File, pos: i64, expected: [u8; 4]) -> bool {
    read_at(file, pos, 4).is_ok_and(|b| b == expected)
}

fn zip64_field(extra: &[u8]) -> Option<(usize, &[u8])> {
    let mut at = 0;
    while at + 4 < extra.len() {
        let (tag, size) = (u16_at(extra, at)?, usize::from(u16_at(extra, at + 2)?));
        at += 4;
        if at + size > extra.len() {
            return None;
        }
        if tag == 1 {
            return Some((size, extra.get(at..)?));
        }
        at += size;
    }
    None
}

fn zip64_sizes(field: &[u8], size: &mut u64, compressed_size: &mut u64) {
    if *size == MAGIC32 {
        let Some(value) = i64_at(field, 0) else {
            return;
        };
        *size = value.wrap();
    }
    if *compressed_size == MAGIC32
        && let Some(value) = i64_at(field, 8)
    {
        *compressed_size = value.wrap();
    }
}

fn zip64_span(field: &[u8], mut size: usize, values: [&mut u64; 3]) {
    let mut at = 0;
    for value in values {
        if *value != MAGIC32 {
            continue;
        }
        let read = if size < 8 { None } else { i64_at(field, at) };
        let Some(read) = read else {
            return;
        };
        *value = read.wrap();
        size -= 8;
        at += 8;
    }
}

fn check_zip64(cen: &[u8], pos: usize, at: usize, size: usize) -> Result<(), ZipError> {
    let (csize, usize_) = (cen_u32(cen, pos + 20)?, cen_u32(cen, pos + 24)?);
    if size == 0 {
        if csize == MAGIC32 || usize_ == MAGIC32 {
            return Err(format("Invalid CEN header (invalid zip64 extra data field size)"));
        }
        return Ok(());
    }
    if ![8, 16, 24, 28].contains(&size) {
        return Err(format("Invalid CEN header (invalid zip64 extra data field size)"));
    }
    if usize_ == MAGIC32 && cen_i64(cen, at)? < 0 {
        return Err(format("Invalid zip64 extra block size value"));
    }
    if csize == MAGIC32 && size >= 16 && cen_i64(cen, at + 8)? < 0 {
        return Err(format("Invalid zip64 extra block compressed size value"));
    }
    Ok(())
}

impl ZipFile {
    pub fn open(path: &Path) -> Result<Self, ZipError> {
        Self::of(File::open(path)?, None)
    }

    fn of(file: File, held: Option<Vec<Range<u64>>>) -> Result<Self, ZipError> {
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
            held,
            missing: OnceLock::new(),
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
        if end.cen_len + ENDHDR_U64 >= u64::from(i32::MAX.unsigned_abs()) {
            return Err(format("invalid END header (central directory size too large)"));
        }
        let want = usize::try_from(end.cen_len + ENDHDR_U64)
            .map_err(|_| format("invalid END header (central directory size too large)"))?;
        self.cen = read_at(&self.file, cen_pos.wrap(), want)?;
        if self.cen.len() != want {
            return Err(format("read CEN tables failed"));
        }
        let _ = end.total;
        let limit = self.cen.len() - ENDHDR;
        let mut pos = 0;
        while pos + CENHDR <= limit {
            let name_len = self.check_entry(pos)?;
            let entry = self
                .entry_at(pos, None)
                .ok_or(format("invalid CEN header (bad header size)"))?;
            self.entries.push(entry);
            pos += CENHDR
                + name_len
                + usize::from(cen_u16(&self.cen, pos + 32)?)
                + usize::from(cen_u16(&self.cen, pos + 30)?);
        }
        if pos + ENDHDR != self.cen.len() {
            return Err(format("invalid CEN header (bad header size)"));
        }
        Ok(())
    }

    fn check_entry(&self, pos: usize) -> Result<usize, ZipError> {
        let cen = &self.cen;
        if !cen.get(pos..).is_some_and(|b| b.starts_with(b"PK\x01\x02")) {
            return Err(format("invalid CEN header (bad signature)"));
        }
        if cen_u16(cen, pos + 8)? & 1 != 0 {
            return Err(format("invalid CEN header (encrypted entry)"));
        }
        let method = cen_u16(cen, pos + 10)?;
        if method != STORED && method != DEFLATED {
            return Err(format("invalid CEN header (bad compression method)"));
        }
        let name_len = usize::from(cen_u16(cen, pos + 28)?);
        let name_at = pos + CENHDR;
        if name_at + name_len > cen.len() - ENDHDR {
            return Err(format("invalid CEN header (bad header size)"));
        }
        let extra_len = usize::from(cen_u16(cen, pos + 30)?);
        if extra_len > 0 {
            self.check_extra(pos, name_at + name_len, extra_len)?;
        }
        let name = cen
            .get(name_at..name_at + name_len)
            .ok_or(format("invalid CEN header (bad header size)"))?;
        if std::str::from_utf8(name).is_err() {
            return Err(format("invalid CEN header (bad entry name)"));
        }
        Ok(name_len)
    }

    fn check_extra(&self, pos: usize, start: usize, len: usize) -> Result<(), ZipError> {
        let cen = &self.cen;
        let end = start + len;
        if end > cen.len() {
            return Err(format("Invalid CEN header (extra data field size too long)"));
        }
        let mut at = start;
        while at + 4 <= end {
            let tag = cen_u16(cen, at)?;
            let size = usize::from(cen_u16(cen, at + 2)?);
            at += 4;
            if at + size > end {
                return Err(format("Invalid CEN header (invalid extra data field size)"));
            }
            if tag == 1 {
                check_zip64(cen, pos, at, size)?;
            }
            at += size;
        }
        Ok(())
    }

    fn entry_at(&self, pos: usize, name: Option<&str>) -> Option<Entry> {
        let cen = &self.cen;
        let name_len = usize::from(u16_at(cen, pos + 28)?);
        let extra_len = usize::from(u16_at(cen, pos + 30)?);
        let raw = cen.get(pos + CENHDR..pos + CENHDR + name_len)?;
        let own = String::from_utf8_lossy(raw).into_owned();
        let name = match name {
            Some(n) if name_len > 0 && !n.is_empty() && raw.ends_with(b"/") && !n.ends_with('/') => format!("{n}/"),
            Some(n) => n.to_owned(),
            None => own,
        };
        let mut size = u32_at(cen, pos + 24)?;
        let mut compressed_size = u32_at(cen, pos + 20)?;
        let extra = cen.get(pos + CENHDR + name_len..pos + CENHDR + name_len + extra_len)?;
        if let Some((_, field)) = zip64_field(extra) {
            zip64_sizes(field, &mut size, &mut compressed_size);
        }
        Some(Entry {
            name,
            size,
            compressed_size,
            method: u16_at(cen, pos + 10)?,
            position: pos,
        })
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn entry(&self, name: &str) -> Option<Entry> {
        let exact = self
            .entries
            .iter()
            .rev()
            .find(|e| self.raw_name(e) == Some(name.as_bytes()));
        let found = exact.or_else(|| {
            let slashed = format!("{name}/");
            self.entries
                .iter()
                .rev()
                .find(|e| self.raw_name(e) == Some(slashed.as_bytes()))
        })?;
        self.entry_at(found.position, Some(name))
    }

    fn raw_name(&self, entry: &Entry) -> Option<&[u8]> {
        let len = usize::from(u16_at(&self.cen, entry.position + 28)?);
        self.cen.get(entry.position + CENHDR..entry.position + CENHDR + len)
    }

    pub fn read(&self, entry: &Entry, limit: usize) -> Result<Vec<u8>, ZipError> {
        self.needs_entry(entry.position)?;
        let (data_at, remaining) = self.data_span(entry.position)?;
        self.needs(data_at, remaining)?;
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

    fn placed(&self, pos: usize) -> Result<(i64, u64), ZipError> {
        let cen = &self.cen;
        let mut remaining = cen_u32(cen, pos + 20)?;
        let mut size = cen_u32(cen, pos + 24)?;
        let mut offset = cen_u32(cen, pos + 42)?;
        if remaining == MAGIC32 || size == MAGIC32 || offset == MAGIC32 {
            let name_len = usize::from(cen_u16(cen, pos + 28)?);
            let start = pos + CENHDR + name_len;
            let end = start + usize::from(cen_u16(cen, pos + 30)?);
            let extra = cen.get(start..end).unwrap_or_default();
            if let Some((field_size, field)) = zip64_field(extra) {
                zip64_span(field, field_size, [&mut size, &mut remaining, &mut offset]);
            }
        }
        Ok((Wrap::<i64>::wrap(offset).wrapping_add(self.locpos.wrap()), remaining))
    }

    fn data_span(&self, pos: usize) -> Result<(i64, u64), ZipError> {
        let (local, remaining) = self.placed(pos)?;
        let header = read_at(&self.file, local, LOCHDR)?;
        if header.len() != LOCHDR {
            return Err(format("ZipFile error reading zip file"));
        }
        if !header.starts_with(b"PK\x03\x04") {
            return Err(format("ZipFile invalid LOC header (bad signature)"));
        }
        let name_len = u16_at(&header, 26).ok_or(format("ZipFile error reading zip file"))?;
        let extra_len = u16_at(&header, 28).ok_or(format("ZipFile error reading zip file"))?;
        let start = local + LOCHDR_I64 + i64::from(name_len) + i64::from(extra_len);
        Ok((start, remaining))
    }
}

fn find_end(file: &File, length: u64) -> Result<End, ZipError> {
    let length: i64 = length.wrap();
    let min_hdr = (length - END_MAXLEN).max(0);
    let min_pos = min_hdr - (READBLOCKSZ - ENDHDR_I64);
    let mut pos = length - READBLOCKSZ;
    while pos >= min_pos {
        let block = read_block(file, pos)?;
        if let Some(end) = block_end(file, &block, pos, length) {
            return Ok(end);
        }
        pos -= READBLOCKSZ - ENDHDR_I64;
    }
    Err(format("zip END header not found"))
}

fn read_block(file: &File, pos: i64) -> Result<Vec<u8>, ZipError> {
    let off = if pos < 0 { -pos } else { 0 };
    let zeros = usize::try_from(off).map_err(|_| format("zip END header not found"))?;
    let want = usize::try_from(READBLOCKSZ - off).map_err(|_| format("zip END header not found"))?;
    let mut block = vec![0u8; zeros];
    let read = read_at(file, pos + off, want)?;
    if read.len() != want {
        return Err(format("zip END header not found"));
    }
    block.extend(read);
    Ok(block)
}

fn end_record(record: &[u8], record_at: u64) -> Option<(End, i64)> {
    let end = End {
        total: u64::from(u16_at(record, 10)?),
        cen_len: u32_at(record, 12)?,
        cen_off: u32_at(record, 16)?,
        record_at,
    };
    Some((end, i64::from(u16_at(record, 20)?)))
}

fn block_end(file: &File, block: &[u8], pos: i64, length: i64) -> Option<End> {
    for (i, record) in block.windows(ENDHDR).enumerate().rev() {
        if !record.starts_with(b"PK\x05\x06") {
            continue;
        }
        let Ok(i) = i64::try_from(i) else {
            continue;
        };
        let Some((mut end, comment)) = end_record(record, (pos + i).wrap()) else {
            continue;
        };
        if Wrap::<i64>::wrap(end.record_at) + ENDHDR_I64 + comment != length && !directory_found(file, &end) {
            continue;
        }
        zip64_end(file, &mut end);
        return Some(end);
    }
    None
}

fn directory_found(file: &File, end: &End) -> bool {
    let cen_pos = Wrap::<i64>::wrap(end.record_at) - Wrap::<i64>::wrap(end.cen_len);
    let loc_pos = cen_pos - Wrap::<i64>::wrap(end.cen_off);
    cen_pos >= 0 && loc_pos >= 0 && signature(file, cen_pos, *b"PK\x01\x02") && signature(file, loc_pos, *b"PK\x03\x04")
}

fn zip64_end(file: &File, end: &mut End) {
    if end.record_at < ZIP64_LOCHDR_U64 {
        return;
    }
    let Ok(locator) = read_at(file, (end.record_at - ZIP64_LOCHDR_U64).wrap(), ZIP64_LOCHDR) else {
        return;
    };
    if locator.len() != ZIP64_LOCHDR || !locator.starts_with(b"PK\x06\x07") {
        return;
    }
    let Some(end64_pos) = i64_at(&locator, 8) else {
        return;
    };
    let Ok(record) = read_at(file, end64_pos, ZIP64_ENDHDR) else {
        return;
    };
    if record.len() != ZIP64_ENDHDR || !record.starts_with(b"PK\x06\x06") {
        return;
    }
    let (Some(cen_len), Some(cen_off), Some(total)) = (i64_at(&record, 40), i64_at(&record, 48), i64_at(&record, 32))
    else {
        return;
    };
    let (cen_len, cen_off, total): (u64, u64, u64) = (cen_len.wrap(), cen_off.wrap(), total.wrap());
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
        record_at: end64_pos.wrap(),
    };
}

struct Stored<'a> {
    file: &'a File,
    at: i64,
    remaining: u64,
}

impl Stored<'_> {
    fn next(&mut self) -> io::Result<Vec<u8>> {
        let want = usize::try_from(self.remaining.min(1 << 16)).unwrap_or(1 << 16);
        let block = read_at(self.file, self.at, want)?;
        self.at += i64::try_from(block.len()).map_err(io::Error::other)?;
        self.remaining = if block.len() < want {
            0
        } else {
            self.remaining - to_u64(block.len())?
        };
        Ok(block)
    }
}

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
                input = vec![0];
                ended = true;
            }
            used = 0;
        }
        let want = (limit - out.len()).min(buf.len());
        let (before_in, before_out) = (inflater.total_in(), inflater.total_out());
        let pending = input.get(used..).ok_or(format("invalid deflate data"))?;
        let space = buf.get_mut(..want).ok_or(format("invalid deflate data"))?;
        let status = inflater
            .decompress(pending, space, FlushDecompress::None)
            .map_err(|_| format("invalid deflate data"))?;
        let consumed = usize::try_from(inflater.total_in() - before_in).unwrap_or(0);
        let produced = usize::try_from(inflater.total_out() - before_out).unwrap_or(0);
        used += consumed;
        out.extend_from_slice(space.get(..produced).ok_or(format("invalid deflate data"))?);
        if status == Status::StreamEnd {
            break;
        }
        if consumed == 0 && produced == 0 && used < input.len() {
            return Err(format("invalid deflate data"));
        }
    }
    Ok(out)
}
