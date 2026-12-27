use std::fs::File;
use std::io::{BufReader, Read as _, Seek as _, SeekFrom};
use std::path::Path;

const LARGEST_PART: u64 = 8 << 20;
const MOST_STEPS: u32 = 200_000;

pub(super) struct Source {
    file: BufReader<File>,
    size: u64,
    steps: u32,
}

impl Source {
    pub(super) fn open(path: &Path) -> Option<Self> {
        let file = File::open(path).ok()?;
        let size = file.metadata().ok()?.len();
        Some(Self {
            file: BufReader::new(file),
            size,
            steps: 0,
        })
    }

    pub(super) const fn size(&self) -> u64 {
        self.size
    }

    pub(super) fn at(&mut self, place: u64, length: u64) -> Option<Vec<u8>> {
        self.steps += 1;
        let end = place.checked_add(length)?;
        if self.steps > MOST_STEPS || length > LARGEST_PART || end > self.size {
            return None;
        }
        self.file.seek(SeekFrom::Start(place)).ok()?;
        let mut bytes = vec![0; usize::try_from(length).ok()?];
        self.file.read_exact(&mut bytes).ok()?;
        Some(bytes)
    }

    pub(super) fn up_to(&mut self, place: u64, most: u64) -> Option<Vec<u8>> {
        let there = self.size.checked_sub(place)?;
        self.at(place, there.min(most))
    }
}

pub(super) fn number(bytes: &[u8]) -> Option<u64> {
    if bytes.len() > 8 {
        return None;
    }
    Some(bytes.iter().fold(0, |sum, byte| (sum << 8) | u64::from(*byte)))
}

pub(super) fn part(bytes: &[u8], from: usize, length: usize) -> Option<u64> {
    number(bytes.get(from..from.checked_add(length)?)?)
}
