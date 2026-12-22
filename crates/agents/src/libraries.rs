use std::path::PathBuf;
use std::sync::Arc;

use crate::cache::ProgramCache;
use crate::recipes::document::{Companion, Library, loader};
use crate::tar::TarEntry;

pub const LIBRARIES: [&str; 5] = ["libc.so.6", "libm.so.6", "libpthread.so.0", "libdl.so.2", "librt.so.1"];
const EXECUTABLE: u32 = 0o755;

#[derive(Debug, Clone)]
pub enum Libraries {
    Folder(PathBuf),
    Packages {
        cache: Arc<ProgramCache>,
        packages: Vec<Library>,
    },
}

#[derive(Debug, Clone)]
pub struct Companions {
    pub cache: Arc<ProgramCache>,
    pub programs: Vec<Companion>,
}

impl Companions {
    pub fn archives(&self) -> Result<Vec<(String, Vec<u8>)>, String> {
        let read = |one: &Companion| Ok((one.name.clone(), self.cache.read(&one.sha256)?));
        self.programs.iter().map(read).collect()
    }
}

impl Libraries {
    pub fn entries(&self, platform: &str) -> Result<Vec<TarEntry>, String> {
        let (folder, loader) = loader(platform).ok_or_else(|| format!("There is no C library for {platform}"))?;
        let mut entries = Vec::new();
        for (name, bytes) in self.files(loader)? {
            let folder = if name == loader { folder } else { "lib" };
            entries.push(TarEntry::new(&format!("{folder}/{name}"), Some(bytes), EXECUTABLE).map_err(|e| e.0)?);
        }
        Ok(entries)
    }

    fn files(&self, loader: &str) -> Result<Vec<(String, Vec<u8>)>, String> {
        let folder = match self {
            Self::Folder(folder) => folder,
            Self::Packages { cache, packages } => return packaged(cache, packages),
        };
        [loader]
            .into_iter()
            .chain(LIBRARIES)
            .map(|name| {
                let path = folder.join(name);
                let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                Ok((name.to_owned(), bytes))
            })
            .collect()
    }
}

fn packaged(cache: &ProgramCache, packages: &[Library]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut files = Vec::new();
    for package in packages {
        files.extend(crate::debian::files(&cache.read(&package.sha256)?, &package.files)?);
    }
    Ok(files)
}
