use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, BufWriter, Read as _, Seek as _, SeekFrom, Write};
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use super::manifest::inside;
use super::{Database, FILES, FORMAT, Listed, MANAGER, MANIFEST, Manifest, Packed, SIGNATURE, digest};

const LEVEL: i32 = 19;
const LONG_WINDOW: u32 = 27;

#[derive(Debug, Clone)]
pub struct Contents<'a> {
    pub tree: &'a Path,
    pub manager: &'a Path,
    pub version: &'a str,
    pub build: u32,
    pub commit: &'a str,
    pub system: &'a str,
    pub processor: &'a str,
    pub glibc: &'a str,
    pub database: Database,
    pub whats_new: &'a [String],
}

pub fn pack(contents: &Contents<'_>, bundle: &Path) -> io::Result<Manifest> {
    if !super::manifest::is_news(contents.whats_new) {
        return Err(io::Error::other(
            "what's new is at most 12 plain sentences of 200 characters",
        ));
    }
    let mut sources = BTreeMap::new();
    gather(contents.tree, "", &mut sources)?;
    let mut files = Vec::with_capacity(sources.len());
    for (path, source) in &sources {
        let (sha256, bytes) = digest(File::open(source)?)?;
        files.push(Listed {
            path: path.clone(),
            bytes,
            sha256,
            program: fs::metadata(source)?.permissions().mode() & 0o111 != 0,
        });
    }
    let archive = bundle.with_extension("files.partial");
    let packed = compress(&files, &sources, &archive);
    let written = packed.and_then(|files_archive| {
        let (sha256, bytes) = digest(File::open(contents.manager)?)?;
        let manifest = Manifest {
            format: FORMAT,
            version: contents.version.to_owned(),
            build: contents.build,
            commit: contents.commit.to_owned(),
            system: contents.system.to_owned(),
            processor: contents.processor.to_owned(),
            glibc: contents.glibc.to_owned(),
            database: contents.database,
            manager: Packed { bytes, sha256 },
            files_archive,
            files,
            whats_new: contents.whats_new.to_vec(),
        };
        let mut text = serde_json::to_vec_pretty(&manifest)?;
        text.push(b'\n');
        Manifest::parse(&text).map_err(io::Error::other)?;
        assemble(bundle, contents.manager, &text, &archive)?;
        Ok(manifest)
    });
    drop(fs::remove_file(&archive));
    written
}

pub fn sign(unsigned: &Path, signature: &Path, signed: &Path) -> io::Result<()> {
    let mut parts = BTreeMap::new();
    let mut archive = tar::Archive::new(File::open(unsigned)?);
    for entry in archive.entries_with_seek()? {
        let entry = entry?;
        parts.insert(entry.path()?.into_owned(), (entry.raw_file_position(), entry.size()));
    }
    let part = |name: &str| -> io::Result<io::Take<File>> {
        let (start, bytes) = parts
            .get(Path::new(name))
            .ok_or_else(|| io::Error::other(format!("the bundle has no {name}")))?;
        let mut file = File::open(unsigned)?;
        file.seek(SeekFrom::Start(*start))?;
        Ok(file.take(*bytes))
    };
    let mut manifest = Vec::new();
    part(MANIFEST)?.read_to_end(&mut manifest)?;
    let mut out = tar::Builder::new(BufWriter::new(File::create_new(signed)?));
    let (manager, files) = (part(MANAGER)?, part(FILES)?);
    append(&mut out, MANAGER, manager.limit(), true, manager)?;
    append(&mut out, MANIFEST, length(&manifest), false, manifest.as_slice())?;
    let signature = fs::read(signature)?;
    append(&mut out, SIGNATURE, length(&signature), false, signature.as_slice())?;
    append(&mut out, FILES, files.limit(), false, files)?;
    out.into_inner()?.flush()
}

fn length(bytes: &[u8]) -> u64 {
    u64::try_from(bytes.len()).unwrap_or(u64::MAX)
}

fn assemble(bundle: &Path, manager: &Path, manifest: &[u8], files: &Path) -> io::Result<()> {
    let mut out = tar::Builder::new(BufWriter::new(File::create(bundle)?));
    append(
        &mut out,
        MANAGER,
        fs::metadata(manager)?.len(),
        true,
        File::open(manager)?,
    )?;
    append(&mut out, MANIFEST, length(manifest), false, manifest)?;
    append(&mut out, FILES, fs::metadata(files)?.len(), false, File::open(files)?)?;
    out.into_inner()?.flush()
}

fn append(
    out: &mut tar::Builder<impl Write>,
    name: &str,
    bytes: u64,
    program: bool,
    from: impl io::Read,
) -> io::Result<()> {
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(tar::EntryType::Regular);
    header.set_mode(if program { 0o755 } else { 0o644 });
    header.set_size(bytes);
    header.set_uid(0);
    header.set_gid(0);
    header.set_mtime(0);
    out.append_data(&mut header, name, from)
}

fn compress(files: &[Listed], sources: &BTreeMap<String, PathBuf>, archive: &Path) -> io::Result<Packed> {
    let mut encoder = zstd::Encoder::new(BufWriter::new(File::create(archive)?), LEVEL)?;
    encoder.long_distance_matching(true)?;
    encoder.window_log(LONG_WINDOW)?;
    let mut out = tar::Builder::new(encoder);
    for file in files {
        let source = sources
            .get(&file.path)
            .ok_or_else(|| io::Error::other("a file went missing"))?;
        append(&mut out, &file.path, file.bytes, file.program, File::open(source)?)?;
    }
    out.into_inner()?.finish()?.flush()?;
    let (sha256, bytes) = digest(File::open(archive)?)?;
    Ok(Packed { bytes, sha256 })
}

fn gather(folder: &Path, prefix: &str, found: &mut BTreeMap<String, PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| io::Error::other("a file's name isn't text"))?;
        let path = format!("{prefix}{name}");
        if !inside(&path) {
            return Err(io::Error::other(format!("{path} can't be in a bundle")));
        }
        let kind = fs::metadata(entry.path())?;
        if kind.is_dir() {
            gather(&entry.path(), &format!("{path}/"), found)?;
        } else if kind.is_file() {
            found.insert(path, entry.path());
        } else {
            return Err(io::Error::other(format!("{path} isn't a file")));
        }
    }
    Ok(())
}
