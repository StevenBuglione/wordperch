//! A comic's archive as `Comic.each` visits it: every file (not directory) in stored order, each readable only
//! while it is visited, at most [`MAX_PAGE_BYTES`] of it. ZIP is `java.util.zip.ZipFile` ([`crate::zip`]); 7z is
//! read by sevenz-rust2 the way Commons Compress 1.27.1's `SevenZFile` reads it. RAR is the helper's.

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use sevenz_rust2::{Archive as SevenZ, ArchiveEntry, BlockDecoder, EncoderMethod, Password};

use super::{ComicError, Kind, MAX_PAGE_BYTES};
use crate::zip::ZipFile;

/// Reads the file being visited: its bytes, or `comic_page_limit` past [`MAX_PAGE_BYTES`].
pub type ReadEntry<'r> = dyn FnMut() -> Result<Vec<u8>, ComicError> + 'r;

/// Visits a file by name; it may read the file through the reader it is handed.
pub type Visit<'v> = dyn FnMut(&str, &mut ReadEntry<'_>) -> Result<(), ComicError> + 'v;

/// A comic archive, visited file by file.
pub trait Archive {
    fn kind(&self) -> Kind;

    /// Visits every file in stored order. `wanted` says ahead which files `visit` reads: a solid archive is only
    /// decoded as far as that needs. A file that isn't wanted must not be read.
    fn each(&mut self, wanted: &dyn Fn(&str) -> bool, visit: &mut Visit<'_>) -> Result<(), ComicError>;
}

/// `bounded()`: an entry's bytes, refused past [`MAX_PAGE_BYTES`].
pub fn bounded(bytes: Vec<u8>) -> Result<Vec<u8>, ComicError> {
    if bytes.len() > MAX_PAGE_BYTES {
        Err(ComicError::refused("comic_page_limit"))
    } else {
        Ok(bytes)
    }
}

/// Opens a ZIP or 7z comic.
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

/// The coders Commons Compress 1.27.1 decodes (`Coders`), less DEFLATE64, which sevenz-rust2 doesn't decode
/// (documented), and AES, which fails without a password when an entry is read.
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

/// The most a 7z dictionary may take, in KiB: Java's heap is the server's limit there.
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

/// `SevenZFile`'s queue of entry streams in the folder being read (`deferredBlockStreams`). An entry without data
/// empties it; if that drops an entry no one read, the folder stream is no longer where the next entry starts,
/// and Commons Compress reads the wrong bytes for every later entry of the folder (here: `invalid_comic`).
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

/// An entry's bytes as `bounded()` reads them through `SevenZFile.read`, its CRC checked when all were read.
fn read_entry(entry: &ArchiveEntry, reader: &mut dyn Read, folder: &Folder) -> Result<Vec<u8>, ComicError> {
    if entry.size == 0 {
        return Ok(Vec::new());
    }
    if folder.shifted {
        return Err(ComicError::invalid());
    }
    let take = entry.size.min(MAX_PAGE_BYTES as u64 + 1);
    let mut bytes = Vec::new();
    reader
        .take(take)
        .read_to_end(&mut bytes)
        .map_err(|_| ComicError::invalid())?;
    if (bytes.len() as u64) < take {
        return Err(ComicError::invalid());
    }
    if bytes.len() as u64 == entry.size && entry.has_crc {
        let mut crc = flate2::Crc::new();
        crc.update(&bytes);
        if u64::from(crc.sum()) != entry.crc {
            return Err(ComicError::invalid());
        }
    }
    bounded(bytes)
}

impl SevenZip {
    /// The files of one block, from the decoder, until the last one `visit` reads.
    fn block(
        &mut self,
        block: usize,
        last_wanted: Option<usize>,
        wanted: &dyn Fn(&str) -> bool,
        visit: &mut Visit<'_>,
    ) -> Result<usize, ComicError> {
        let first = self.archive.stream_map.block_first_file_index[block];
        let coders = &self.archive.blocks[block].coders;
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
            // Commons Compress asks for the password when the first entry is read.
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
            if !entry.is_directory {
                let mut read = || {
                    folder.unread = false;
                    read_entry(entry, reader, &folder)
                };
                if let Err(error) = visit(&entry.name, &mut read) {
                    failure = Some(error);
                    return Err(sevenz_rust2::Error::Other("stopped".into()));
                }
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
        for (i, file) in self.archive.files.iter().enumerate() {
            if let Some(block) = self.archive.stream_map.file_block_index[i]
                && !file.is_directory
                && file.size > 0
                && wanted(&file.name)
            {
                last_wanted[block] = Some(i);
            }
        }
        let mut i = 0;
        while i < count {
            match self.archive.stream_map.file_block_index[i] {
                Some(block) if self.archive.stream_map.block_first_file_index[block] == i => {
                    let resumed = self.block(block, last_wanted[block], wanted, visit)?;
                    // The rest of the block: none of it is read, and an empty entry only empties a queue.
                    i = self.rest(resumed.max(i), block, visit)?;
                }
                Some(_) => return Err(ComicError::invalid()),
                None => {
                    let file = &self.archive.files[i];
                    if !file.is_directory {
                        visit(&file.name, &mut || Ok(Vec::new()))?;
                    }
                    i += 1;
                }
            }
        }
        Ok(())
    }
}

impl SevenZip {
    /// Visits the files of `block` from `from` on that its decoder didn't hand over; none with data is wanted.
    fn rest(&self, from: usize, block: usize, visit: &mut Visit<'_>) -> Result<usize, ComicError> {
        let map = &self.archive.stream_map.file_block_index;
        let end = map
            .iter()
            .rposition(|b| *b == Some(block))
            .map_or(from, |last| last + 1);
        for file in self.archive.files.iter().take(end).skip(from) {
            if !file.is_directory {
                // Only an empty file is read here: it is in no block, and reads as nothing.
                let empty = !file.has_stream || file.size == 0;
                visit(&file.name, &mut || {
                    if empty {
                        Ok(Vec::new())
                    } else {
                        Err(ComicError::invalid())
                    }
                })?;
            }
        }
        Ok(end.max(from))
    }
}
