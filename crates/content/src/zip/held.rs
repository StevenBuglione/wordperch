use std::fs::File;
use std::ops::Range;

use super::{LOCHDR, ZipError, ZipFile, cen_u16, find_end, format, to_u64};

impl ZipFile {
    pub(crate) fn of_parts(file: File, held: Vec<Range<u64>>) -> Result<Self, ZipError> {
        Self::of(file, Some(held))
    }

    pub(crate) fn missing(&self) -> Option<Range<u64>> {
        self.missing.get().cloned()
    }

    pub(super) fn needs(&self, start: i64, length: u64) -> Result<(), ZipError> {
        let Some(held) = &self.held else { return Ok(()) };
        let start = u64::try_from(start).map_err(|_| format("ZipFile error reading zip file"))?;
        let wanted = start..start.saturating_add(length);
        if held
            .iter()
            .any(|part| part.start <= wanted.start && wanted.end <= part.end)
        {
            return Ok(());
        }
        let _ = self.missing.set(wanted);
        Err(format("this part of the file isn't here"))
    }

    pub(super) fn needs_entry(&self, pos: usize) -> Result<(), ZipError> {
        let (local, remaining) = self.placed(pos)?;
        let names = u64::from(cen_u16(&self.cen, pos + 28)?) + u64::from(cen_u16(&self.cen, pos + 30)?);
        self.needs(local, (to_u64(LOCHDR)? + names).saturating_add(remaining))
    }
}

pub(crate) fn directory(file: &File, length: u64) -> Result<Range<u64>, ZipError> {
    let end = find_end(file, length)?;
    let start = end
        .record_at
        .checked_sub(end.cen_len)
        .ok_or(format("invalid END header (bad central directory size)"))?;
    Ok(start..end.record_at)
}
