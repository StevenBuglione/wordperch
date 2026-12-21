use std::io::Read;

use crate::tar;

const MAGIC: &[u8] = b"!<arch>\n";
const HEADER: usize = 60;
const LARGEST: u64 = 128 << 20;
const DICTIONARY_KIB: u32 = 128 * 1024;
const FOLDERS: [&str; 4] = ["lib/", "lib64/", "usr/lib/", "usr/lib64/"];

pub(crate) fn files(package: &[u8], names: &[String]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let data = data(package)?;
    let mut found = tar::regular(&data, |path| wanted(path, names)).map_err(|_| unreadable())?;
    names
        .iter()
        .map(|name| {
            let mut matching = found.extract_if(.., |file| base(&file.path) == name);
            let first = matching.next();
            let another = matching.next().is_some();
            match first {
                Some(file) if !another => Ok((name.clone(), file.bytes)),
                Some(_) => Err(format!("The library package holds more than one {name}")),
                None => Err(format!("The library package doesn't hold {name}")),
            }
        })
        .collect()
}

fn unreadable() -> String {
    "The library package isn't a readable Debian package".to_owned()
}

fn base(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn wanted(path: &str, names: &[String]) -> bool {
    let path = path.strip_prefix("./").unwrap_or(path);
    FOLDERS.iter().any(|folder| path.starts_with(folder)) && names.iter().any(|name| name == base(path))
}

fn data(package: &[u8]) -> Result<Vec<u8>, String> {
    let mut rest = package.strip_prefix(MAGIC).ok_or_else(unreadable)?;
    while !rest.is_empty() {
        let (header, after) = rest.split_at_checked(HEADER).ok_or_else(unreadable)?;
        let field = |from: usize, to: usize| {
            header
                .get(from..to)
                .and_then(|bytes| std::str::from_utf8(bytes).ok())
                .map(str::trim)
        };
        let name = field(0, 16).ok_or_else(unreadable)?.trim_end_matches('/');
        let size: usize = field(48, 58)
            .and_then(|size| size.parse().ok())
            .ok_or_else(unreadable)?;
        let content = after.get(..size).ok_or_else(unreadable)?;
        match name {
            "data.tar" => return unpacked(content),
            "data.tar.gz" => return unpacked(flate2::read::GzDecoder::new(content)),
            "data.tar.xz" => {
                return unpacked(lzma_rust2::XzReader::new_mem_limit(content, false, DICTIONARY_KIB));
            }
            other if other.starts_with("data.tar") => {
                return Err(format!(
                    "The library package is packed as {other}, which WordPerch can't read"
                ));
            }
            _ => rest = after.get(size.next_multiple_of(2)..).unwrap_or_default(),
        }
    }
    Err(unreadable())
}

fn unpacked(content: impl Read) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    content
        .take(LARGEST + 1)
        .read_to_end(&mut out)
        .map_err(|_| unreadable())?;
    if u64::try_from(out.len()).map_or(true, |size| size > LARGEST) {
        return Err("The library package is larger than WordPerch allows".to_owned());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use super::*;
    use crate::tar::TarEntry;

    fn member(name: &str, content: &[u8]) -> Vec<u8> {
        let mut out = format!(
            "{name:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
            0,
            0,
            0,
            "100644",
            content.len()
        )
        .into_bytes();
        out.extend_from_slice(content);
        if content.len() % 2 == 1 {
            out.push(b'\n');
        }
        out
    }

    fn package(name: &str, data: &[u8]) -> Vec<u8> {
        [
            MAGIC,
            &member("debian-binary", b"2.0\n"),
            &member("control.tar.xz", b"odd"),
            &member(name, data),
        ]
        .concat()
    }

    fn tar(files: &[(&str, &[u8])]) -> Vec<u8> {
        let entries: Vec<TarEntry> = files
            .iter()
            .map(|(path, bytes)| TarEntry::new(path, Some(bytes.to_vec()), 0o755).unwrap())
            .collect();
        tar::write(&entries)
    }

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    fn with_link(mut data: Vec<u8>) -> Vec<u8> {
        let mut link = tar(&[("./usr/lib64/libc.so.6", b"")]);
        link[156] = b'2';
        link.truncate(512);
        link.append(&mut data);
        link
    }

    #[test]
    fn named_libraries_come_out_of_each_kind_of_package() {
        let data = with_link(tar(&[
            ("./usr/share/doc/libc.so.6", b"documentation"),
            ("./usr/lib/x86_64-linux-gnu/libc.so.6", b"synthetic libc"),
            ("./usr/lib/x86_64-linux-gnu/libm.so.6", b"synthetic libm"),
        ]));
        let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gzip.write_all(&data).unwrap();
        let mut xz = lzma_rust2::XzWriter::new(Vec::new(), lzma_rust2::XzOptions::with_preset(1)).unwrap();
        xz.write_all(&data).unwrap();
        for package in [
            package("data.tar", &data),
            package("data.tar.gz", &gzip.finish().unwrap()),
            package("data.tar.xz", &xz.finish().unwrap()),
        ] {
            assert_eq!(
                files(&package, &names(&["libm.so.6", "libc.so.6"])).unwrap(),
                [
                    ("libm.so.6".to_owned(), b"synthetic libm".to_vec()),
                    ("libc.so.6".to_owned(), b"synthetic libc".to_vec()),
                ]
            );
        }
    }

    #[test]
    fn missing_doubled_and_unreadable_packages_are_refused() {
        let one = names(&["libc.so.6"]);
        let twice = tar(&[("lib/a/libc.so.6", b"a"), ("lib/b/libc.so.6", b"b")]);
        for (package, problem) in [
            (
                package("data.tar", &tar(&[])),
                "The library package doesn't hold libc.so.6",
            ),
            (
                package("data.tar", &twice),
                "The library package holds more than one libc.so.6",
            ),
            (
                package("data.tar.zst", b"x"),
                "The library package is packed as data.tar.zst, which WordPerch can't read",
            ),
            (
                package("data.tar.xz", b"not xz"),
                "The library package isn't a readable Debian package",
            ),
            (
                b"not a package".to_vec(),
                "The library package isn't a readable Debian package",
            ),
            (MAGIC.to_vec(), "The library package isn't a readable Debian package"),
        ] {
            assert_eq!(files(&package, &one).unwrap_err(), problem);
        }
    }
}
