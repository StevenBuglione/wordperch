use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub(super) fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|meta| meta.modified()).ok()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Wasm,
    Jar,
}

pub(super) fn kind(name: &str) -> Option<Kind> {
    match Path::new(name).extension().and_then(std::ffi::OsStr::to_str) {
        Some("wasm") => Some(Kind::Wasm),
        Some("jar") => Some(Kind::Jar),
        _ => None,
    }
}

pub(super) fn files(directory: &Path) -> std::io::Result<Vec<(String, PathBuf)>> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(directory)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if kind(&name).is_some() && entry.file_type()?.is_file() {
            out.push((name, entry.path()));
        }
    }
    out.sort();
    Ok(out)
}

pub(super) fn fingerprint(directory: &Path) -> String {
    let Ok(files) = files(directory) else {
        return String::new();
    };
    files
        .iter()
        .map(|(name, path)| {
            let meta = std::fs::metadata(path).ok();
            let size = meta.as_ref().map_or(0, std::fs::Metadata::len);
            let at = meta.and_then(|meta| meta.modified().ok());
            format!("{name}:{size}:{at:?}")
        })
        .collect::<Vec<_>>()
        .join("|")
}
