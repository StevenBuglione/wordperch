//! The `Content-Type` the server gives a file by its name, from its file-type table (`mimes.txt`): the first type
//! listed for the extension, `application/octet-stream` for one it doesn't list, and `; charset=UTF-8` added to
//! text, SVG and the XML and JavaScript application types.

use std::collections::HashMap;
use std::sync::LazyLock;

const TABLE: &str = include_str!("mimes.txt");

/// Each extension's first type: types in the table's order, extensions in lower case.
static FIRST: LazyLock<HashMap<String, &'static str>> = LazyLock::new(|| {
    let mut first = HashMap::new();
    for line in TABLE.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((mime, extensions)) = line.split_once(',') else {
            continue;
        };
        for extension in extensions.split(' ') {
            first.entry(extension.to_lowercase()).or_insert_with(|| mime.trim());
        }
    }
    first
});

/// The application types that get a charset.
const WITH_CHARSET: [&str; 5] = [
    "application/atom+xml",
    "application/javascript",
    "application/rss+xml",
    "application/xml",
    "application/xml-dtd",
];

/// The type of a file named `name`: by its extension, what follows its last `.`.
pub(crate) fn for_file(name: &str) -> String {
    let extension = name.rsplit_once('.').map_or("", |(_, e)| e);
    let mime = by_extension(extension).unwrap_or("application/octet-stream");
    let lower = mime.to_ascii_lowercase();
    if lower.starts_with("text/") || lower == "image/svg+xml" || WITH_CHARSET.contains(&lower.as_str()) {
        format!("{mime}; charset=UTF-8")
    } else {
        mime.to_owned()
    }
}

/// `ContentType.fromFileExtension`'s first type: the extension in lower case, then what follows each `.` in it.
fn by_extension(extension: &str) -> Option<&'static str> {
    let mut current = extension.strip_prefix('.').unwrap_or(extension).to_lowercase();
    while !current.is_empty() {
        if let Some(mime) = FIRST.get(&current) {
            return Some(mime);
        }
        current = current
            .split_once('.')
            .map_or_else(String::new, |(_, rest)| rest.to_owned());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The types of the reader bundle's files, and of the table beyond them.
    #[test]
    fn types_follow_the_table() {
        for (name, mime) in [
            ("index.html", "text/html; charset=UTF-8"),
            ("main.dart.js", "text/javascript; charset=UTF-8"),
            ("main.dart.mjs", "text/javascript; charset=UTF-8"),
            ("AssetManifest.bin.json", "application/json"),
            ("main.dart.wasm", "application/wasm"),
            ("icon.svg", "image/svg+xml; charset=UTF-8"),
            ("NOTICES", "application/octet-stream"),
            (".last_build_id", "application/octet-stream"),
            ("x.symbols", "application/octet-stream"),
            ("AssetManifest.bin", "application/macbinary"),
            ("main.dart.js.gz", "application/gzip"),
            ("Font.TTF", "font/ttf"),
            ("style.css", "text/css; charset=UTF-8"),
            ("feed.rss", "application/rss+xml; charset=UTF-8"),
            ("page.xml", "application/xml; charset=UTF-8"),
            ("font.woff2", "font/woff2"),
        ] {
            assert_eq!(for_file(name), mime, "{name}");
        }
    }
}
