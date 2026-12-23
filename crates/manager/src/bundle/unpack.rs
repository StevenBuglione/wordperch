use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, BufReader, Read, Seek as _, SeekFrom, Write};
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};
use std::path::Path;

use sha2::{Digest as _, Sha256};
use wordperch_manager_api::Problem;

use super::{Bundle, Listed, MANIFEST, SIGNATURE, damaged, hex};
use crate::layout::MANAGER_PROGRAM;

impl Bundle {
    pub fn unpack(&mut self, folder: &Path) -> Result<(), Problem> {
        DirBuilder::new()
            .mode(0o755)
            .create(folder)
            .map_err(|error| crate::failed("make a folder for the new version", &error))?;
        self.unpack_files(folder)?;
        self.unpack_manager(folder)?;
        let write = |name: &str, bytes: &[u8]| fs::write(folder.join(name), bytes);
        write(MANIFEST, &self.manifest_text)
            .and_then(|()| match &self.signature {
                Some(signature) => write(SIGNATURE, signature),
                None => Ok(()),
            })
            .and_then(|()| Ok(rustix::fs::syncfs(File::open(folder)?)?))
            .map_err(|error| crate::failed("write the new version", &error))
    }

    fn unpack_manager(&mut self, folder: &Path) -> Result<(), Problem> {
        let program = folder.join(MANAGER_PROGRAM);
        let seek = self.file.seek(SeekFrom::Start(self.manager.start));
        seek.map_err(|_| damaged("the manager can't be read"))?;
        let listed = Listed {
            path: MANAGER_PROGRAM.to_owned(),
            bytes: self.manifest.manager.bytes,
            sha256: self.manifest.manager.sha256.clone(),
            program: true,
        };
        place((&self.file).take(self.manager.bytes), &program, &listed)
    }

    fn unpack_files(&mut self, folder: &Path) -> Result<(), Problem> {
        let unreadable = |_: io::Error| damaged("its files can't be unpacked");
        self.file.seek(SeekFrom::Start(self.files.start)).map_err(unreadable)?;
        let packed = BufReader::new((&self.file).take(self.files.bytes));
        let mut archive = tar::Archive::new(zstd::Decoder::with_buffer(packed).map_err(unreadable)?);
        let mut expected = self.manifest.files.iter();
        for entry in archive.entries().map_err(unreadable)? {
            let entry = entry.map_err(unreadable)?;
            let listed = expected
                .next()
                .ok_or_else(|| damaged("it holds more than its manifest names"))?;
            let same = entry.path_bytes().as_ref() == listed.path.as_bytes()
                && entry.header().entry_type().is_file()
                && entry.size() == listed.bytes;
            if !same {
                return Err(damaged("its files aren't the ones its manifest names"));
            }
            let target = folder.join(&listed.path);
            place(entry, &target, listed)?;
        }
        if expected.next().is_some() {
            return Err(damaged("some of its files are missing"));
        }
        Ok(())
    }
}

fn place(mut from: impl Read, target: &Path, listed: &Listed) -> Result<(), Problem> {
    let failed = |error: &io::Error| crate::failed("write the new version", error);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|error| failed(&error))?;
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(if listed.program { 0o755 } else { 0o644 })
        .open(target)
        .map_err(|error| failed(&error))?;
    let mut sha = Sha256::new();
    let mut buffer = vec![0_u8; 128 * 1024];
    let mut total = 0_u64;
    loop {
        let count = from
            .read(&mut buffer)
            .map_err(|_| damaged("its files can't be unpacked"))?;
        if count == 0 {
            break;
        }
        let part = buffer.get(..count).unwrap_or_default();
        total = total.saturating_add(u64::try_from(count).unwrap_or(u64::MAX));
        sha.update(part);
        file.write_all(part).map_err(|error| failed(&error))?;
    }
    if total != listed.bytes || hex(&sha.finalize()) != listed.sha256 {
        return Err(damaged(&format!("{} was changed", listed.path)));
    }
    Ok(())
}
