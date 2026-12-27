use std::fs::File;
use std::io;
use std::ops::Range;
use std::os::unix::fs::FileExt as _;

use crate::epub::{self, Book, MAX_IMAGE_BYTES};
use crate::zip::{ZipFile, directory};

pub const TAIL: u64 = 96 * 1024;
const LEAST: u64 = 16 * 1024;
const MOST: u64 = MAX_IMAGE_BYTES + TAIL;

#[derive(Debug, PartialEq, Eq)]
pub enum Look {
    Needs(Range<u64>),
    Cover(Vec<u8>),
    Nothing,
}

#[derive(Debug)]
pub struct Parts {
    file: File,
    length: u64,
    held: Vec<Range<u64>>,
}

impl Parts {
    pub fn new(length: u64) -> io::Result<Self> {
        let file = tempfile::tempfile()?;
        file.set_len(length)?;
        Ok(Self {
            file,
            length,
            held: Vec::new(),
        })
    }

    pub fn put(&mut self, start: u64, bytes: &[u8]) -> io::Result<()> {
        let end = u64::try_from(bytes.len())
            .ok()
            .and_then(|size| start.checked_add(size))
            .filter(|end| *end <= self.length)
            .ok_or_else(|| io::Error::other("a part beyond the end of its file"))?;
        self.file.write_all_at(bytes, start)?;
        self.held.push(start..end);
        self.held.sort_by_key(|part| part.start);
        self.held.dedup_by(|next, part| {
            let touches = next.start <= part.end;
            if touches {
                part.end = part.end.max(next.end);
            }
            touches
        });
        Ok(())
    }

    pub fn look(&self) -> Look {
        self.inside().unwrap_or(Look::Nothing)
    }

    fn inside(&self) -> Option<Look> {
        let tail = self.length.saturating_sub(TAIL)..self.length;
        if !self.has(&tail) {
            return Some(Look::Needs(tail));
        }
        let listed = directory(&self.file, self.length).ok()?;
        if !self.has(&listed) {
            return self.asking(listed);
        }
        let archive = ZipFile::of_parts(self.file.try_clone().ok()?, self.held.clone()).ok()?;
        let mut book = Book::new(archive);
        let cover = epub::cover(&mut book);
        match book.missing() {
            Some(part) => self.asking(part),
            None => cover.map(Look::Cover),
        }
    }

    fn has(&self, part: &Range<u64>) -> bool {
        self.held
            .iter()
            .any(|held| held.start <= part.start && part.end <= held.end)
    }

    fn asking(&self, part: Range<u64>) -> Option<Look> {
        let end = part.end.max(part.start.saturating_add(LEAST)).min(self.length);
        let fits = part.end <= self.length && end - part.start <= MOST;
        fits.then_some(Look::Needs(part.start..end))
    }
}
