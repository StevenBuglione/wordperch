use std::path::PathBuf;

use crate::recipes::document::loader;
use crate::tar::TarEntry;

pub const LIBRARIES: [&str; 5] = ["libc.so.6", "libm.so.6", "libpthread.so.0", "libdl.so.2", "librt.so.1"];
const EXECUTABLE: u32 = 0o755;

#[derive(Debug, Clone)]
pub enum Libraries {
    Folder(PathBuf),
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
        let Self::Folder(folder) = self;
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
