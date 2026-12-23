use std::fs::File;
use std::io::Read as _;

const LARGEST: u64 = 1 << 20;
const MOST_LINES: usize = 10_000;

pub(crate) struct Playlist {
    pub(crate) title: Option<String>,
    pub(crate) paths: Vec<String>,
}

fn inside(playlist: &str, entry: &str) -> Option<String> {
    let entry = entry.replace('\\', "/");
    if entry.starts_with('/') || entry.contains("://") || entry.get(1..2) == Some(":") {
        return None;
    }
    let mut parts: Vec<&str> = playlist
        .rsplit_once('/')
        .map_or_else(Vec::new, |(dir, _)| dir.split('/').collect());
    for part in entry.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    Some(parts.join("/"))
}

fn words(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap_or_else(|error| error.as_bytes().iter().copied().map(char::from).collect())
}

pub(crate) fn read(path: &str, file: File) -> Option<Playlist> {
    let mut bytes = Vec::new();
    file.take(LARGEST + 1).read_to_end(&mut bytes).ok()?;
    if u64::try_from(bytes.len()).ok()? > LARGEST {
        return None;
    }
    let text = words(bytes);
    let mut playlist = Playlist {
        title: None,
        paths: Vec::new(),
    };
    for line in text
        .trim_start_matches('\u{feff}')
        .lines()
        .take(MOST_LINES)
        .map(str::trim)
    {
        if let Some(title) = line.strip_prefix("#PLAYLIST:") {
            let title: String = title.chars().filter(|c| !c.is_control()).take(300).collect();
            playlist.title = Some(title.trim().to_owned()).filter(|title| !title.is_empty());
        } else if !line.is_empty()
            && !line.starts_with('#')
            && let Some(path) = inside(path, line)
            && !playlist.paths.contains(&path)
        {
            playlist.paths.push(path);
        }
    }
    Some(playlist)
}

#[cfg(test)]
mod tests {
    use std::io::{Seek as _, Write as _};

    use super::*;

    fn parsed(bytes: &[u8]) -> Option<Playlist> {
        let mut file = tempfile::tempfile().unwrap();
        file.write_all(bytes).unwrap();
        file.rewind().unwrap();
        read("lists/evening.m3u8", file)
    }

    #[test]
    fn entries_stay_inside_the_folder() {
        let text = "\u{feff}#EXTM3U\n#PLAYLIST: Evening \n#EXTINF:3,Tide\n../tide.mp3\r\n./fog.mp3\n..\\old\\lamp.mp3\n\
                    ../../secret.mp3\n/etc/passwd\nC:\\music\\x.mp3\nhttp://example.test/x.mp3\n../tide.mp3\n";
        let playlist = parsed(text.as_bytes()).unwrap();
        assert_eq!(playlist.title.as_deref(), Some("Evening"));
        assert_eq!(playlist.paths, ["tide.mp3", "lists/fog.mp3", "old/lamp.mp3"]);
    }

    #[test]
    fn an_old_playlist_that_is_not_utf_8_still_reads() {
        assert_eq!(parsed(b"caf\xe9.mp3\n").unwrap().paths, ["lists/caf\u{e9}.mp3"]);
    }

    #[test]
    fn a_playlist_has_a_size_and_a_length() {
        assert!(parsed(&vec![b'a'; 1_100_000]).is_none());
        let many: String = (0..20_000)
            .flat_map(|n: u32| [n.to_string(), ".mp3\n".to_owned()])
            .collect();
        assert_eq!(parsed(many.as_bytes()).unwrap().paths.len(), MOST_LINES);
    }
}
