use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use sevenz_rust2::{Archive as SevenZ, ArchiveEntry, BlockDecoder, EncoderMethod, Password};

use super::{ComicError, Kind, MAX_PAGE_BYTES};
use crate::zip::ZipFile;

pub type ReadEntry<'r> = dyn FnMut() -> Result<Vec<u8>, ComicError> + 'r;

pub type Visit<'v> = dyn FnMut(&str, &mut ReadEntry<'_>) -> Result<(), ComicError> + 'v;

pub trait Archive {
    fn kind(&self) -> Kind;

    fn each(&mut self, wanted: &dyn Fn(&str) -> bool, visit: &mut Visit<'_>) -> Result<(), ComicError>;
}

pub fn bounded(bytes: Vec<u8>) -> Result<Vec<u8>, ComicError> {
    if bytes.len() > MAX_PAGE_BYTES {
        Err(ComicError::refused("comic_page_limit"))
    } else {
        Ok(bytes)
    }
}

pub fn open(path: &Path, kind: Kind) -> Result<Box<dyn Archive>, ComicError> {
    match kind {
        Kind::Zip => Ok(Box::new(Zip(ZipFile::open(path).map_err(|_| ComicError::invalid())?))),
        Kind::SevenZip => Ok(Box::new(SevenZip::open(path)?)),
        Kind::Rar => Err(ComicError::invalid()),
    }
}

struct Zip(ZipFile);

impl Archive for Zip {
    fn kind(&self) -> Kind {
        Kind::Zip
    }

    fn each(&mut self, _: &dyn Fn(&str) -> bool, visit: &mut Visit<'_>) -> Result<(), ComicError> {
        for entry in self.0.entries().iter().filter(|e| !e.is_directory()) {
            let zip = &self.0;
            let mut read = || bounded(zip.read(entry, MAX_PAGE_BYTES + 1).map_err(|_| ComicError::invalid())?);
            visit(&entry.name, &mut read)?;
        }
        Ok(())
    }
}

const CODERS: [&[u8]; 12] = [
    EncoderMethod::ID_COPY,
    EncoderMethod::ID_LZMA,
    EncoderMethod::ID_LZMA2,
    EncoderMethod::ID_DEFLATE,
    EncoderMethod::ID_BZIP2,
    EncoderMethod::ID_BCJ_X86,
    EncoderMethod::ID_BCJ_PPC,
    EncoderMethod::ID_BCJ_IA64,
    EncoderMethod::ID_BCJ_ARM,
    EncoderMethod::ID_BCJ_ARM_THUMB,
    EncoderMethod::ID_BCJ_SPARC,
    EncoderMethod::ID_DELTA,
];

const MEMORY_LIMIT_KB: usize = 1536 * 1024;

struct SevenZip {
    file: BufReader<File>,
    archive: SevenZ,
}

impl SevenZip {
    fn open(path: &Path) -> Result<Self, ComicError> {
        let mut file = BufReader::new(File::open(path).map_err(|_| ComicError::invalid())?);
        let archive = SevenZ::read_with_memory_limit(&mut file, &Password::empty(), MEMORY_LIMIT_KB)
            .map_err(|_| ComicError::invalid())?;
        Ok(Self { file, archive })
    }
}

#[derive(Debug, Default)]
struct Folder {
    unread: bool,
    shifted: bool,
}

impl Folder {
    fn clear(&mut self) {
        self.shifted |= self.unread;
        self.unread = false;
    }
}

fn read_entry(entry: &ArchiveEntry, reader: &mut dyn Read, folder: &Folder) -> Result<Vec<u8>, ComicError> {
    if entry.size == 0 {
        return Ok(Vec::new());
    }
    if folder.shifted {
        return Err(ComicError::invalid());
    }
    let take = entry.size.min(u64::try_from(MAX_PAGE_BYTES + 1).unwrap_or(u64::MAX));
    let mut bytes = Vec::new();
    reader
        .take(take)
        .read_to_end(&mut bytes)
        .map_err(|_| ComicError::invalid())?;
    let read = u64::try_from(bytes.len()).map_err(|_| ComicError::invalid())?;
    if read < take {
        return Err(ComicError::invalid());
    }
    if read == entry.size && entry.has_crc {
        let mut crc = flate2::Crc::new();
        crc.update(&bytes);
        if u64::from(crc.sum()) != entry.crc {
            return Err(ComicError::invalid());
        }
    }
    bounded(bytes)
}

fn unread_bytes(empty: bool) -> Result<Vec<u8>, ComicError> {
    if empty {
        Ok(Vec::new())
    } else {
        Err(ComicError::invalid())
    }
}

fn visit_entry(
    entry: &ArchiveEntry,
    reader: &mut dyn Read,
    folder: &mut Folder,
    visit: &mut Visit<'_>,
) -> Result<(), ComicError> {
    if entry.is_directory {
        return Ok(());
    }
    let mut read = || {
        folder.unread = false;
        read_entry(entry, reader, folder)
    };
    visit(&entry.name, &mut read)
}

impl SevenZip {
    fn block(
        &mut self,
        block: usize,
        last_wanted: Option<usize>,
        wanted: &dyn Fn(&str) -> bool,
        visit: &mut Visit<'_>,
    ) -> Result<usize, ComicError> {
        let first = *self
            .archive
            .stream_map
            .block_first_file_index
            .get(block)
            .ok_or_else(ComicError::invalid)?;
        let coders = &self.archive.blocks.get(block).ok_or_else(ComicError::invalid)?.coders;
        let aes = |id: &[u8]| id == EncoderMethod::ID_AES256_SHA256;
        let encrypted = coders.iter().any(|c| aes(c.encoder_method_id()));
        if !coders
            .iter()
            .all(|c| aes(c.encoder_method_id()) || CODERS.contains(&c.encoder_method_id()))
        {
            return Err(ComicError::invalid());
        }
        let Some(last) = last_wanted else {
            return Ok(first);
        };
        if encrypted {
            return Err(ComicError::invalid());
        }
        let mut index = first;
        let mut folder = Folder::default();
        let mut failure = None;
        let password = Password::empty();
        let decoder = BlockDecoder::new(1, block, &self.archive, &password, &mut self.file);
        let mut each = |entry: &ArchiveEntry, reader: &mut dyn Read| {
            let at = index;
            index += 1;
            if !entry.has_stream {
                folder.clear();
            } else if !wanted(&entry.name) || entry.is_directory {
                folder.unread |= entry.size > 0;
            }
            if let Err(error) = visit_entry(entry, reader, &mut folder, visit) {
                failure = Some(error);
                return Err(sevenz_rust2::Error::Other("stopped".into()));
            }
            Ok(at < last)
        };
        let result = decoder.for_each_entries(&mut each);
        if let Some(error) = failure {
            return Err(error);
        }
        result.map_err(|_| ComicError::invalid())?;
        Ok(index)
    }
}

impl Archive for SevenZip {
    fn kind(&self) -> Kind {
        Kind::SevenZip
    }

    fn each(&mut self, wanted: &dyn Fn(&str) -> bool, visit: &mut Visit<'_>) -> Result<(), ComicError> {
        let count = self.archive.files.len();
        let mut last_wanted = vec![None; self.archive.blocks.len()];
        let blocks = &self.archive.stream_map.file_block_index;
        for (i, (file, block)) in self.archive.files.iter().zip(blocks).enumerate() {
            let Some(block) = *block else {
                continue;
            };
            if !file.is_directory && file.size > 0 && wanted(&file.name) {
                *last_wanted.get_mut(block).ok_or_else(ComicError::invalid)? = Some(i);
            }
        }
        let mut i = 0;
        while i < count {
            i = self.step(i, &last_wanted, wanted, visit)?;
        }
        Ok(())
    }
}

impl SevenZip {
    fn step(
        &mut self,
        i: usize,
        last_wanted: &[Option<usize>],
        wanted: &dyn Fn(&str) -> bool,
        visit: &mut Visit<'_>,
    ) -> Result<usize, ComicError> {
        let map = &self.archive.stream_map;
        match *map.file_block_index.get(i).ok_or_else(ComicError::invalid)? {
            Some(block) if map.block_first_file_index.get(block) == Some(&i) => {
                let last = *last_wanted.get(block).ok_or_else(ComicError::invalid)?;
                let resumed = self.block(block, last, wanted, visit)?;
                self.rest(resumed.max(i), block, visit)
            }
            Some(_) => Err(ComicError::invalid()),
            None => {
                let file = self.archive.files.get(i).ok_or_else(ComicError::invalid)?;
                if !file.is_directory {
                    visit(&file.name, &mut || Ok(Vec::new()))?;
                }
                Ok(i + 1)
            }
        }
    }

    fn rest(&self, from: usize, block: usize, visit: &mut Visit<'_>) -> Result<usize, ComicError> {
        let map = &self.archive.stream_map.file_block_index;
        let end = map
            .iter()
            .rposition(|b| *b == Some(block))
            .map_or(from, |last| last + 1);
        for file in self
            .archive
            .files
            .iter()
            .take(end)
            .skip(from)
            .filter(|f| !f.is_directory)
        {
            let empty = !file.has_stream || file.size == 0;
            let mut read = || unread_bytes(empty);
            visit(&file.name, &mut read)?;
        }
        Ok(end.max(from))
    }
}
