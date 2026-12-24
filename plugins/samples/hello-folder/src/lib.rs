use wordperch_plugin::audio_files::{self, MOST_AT_ONCE};
use wordperch_plugin::folders::{self, Entry as File, FolderFailure, Opened, Problem, Progress};
use wordperch_plugin::music::{AudioFormat, AudioInfo, Item, Kind, Music, MusicFailure, Page, Stream, Track, View};
use wordperch_plugin::records::{self, Change, Entry};
use wordperch_plugin::{Contributions, Plugin, Schedule, sha256};

const SONGS: &str = "songs";
const ENDINGS: [&str; 3] = ["mp3", "flac", "wav"];

#[derive(Default)]
struct HelloFolder;

fn song(folder: &str, path: &str, stamp: &str, title: Option<String>) -> Change {
    let title = title.unwrap_or_else(|| path.to_owned());
    let entry = Entry {
        id: sha256::hex(format!("{folder}/{path}").as_bytes()),
        order: format!("{folder}/{}", title.to_lowercase()),
        words: String::new(),
        value: [folder, path, stamp, &title].join("\n"),
    };
    records::put(SONGS, entry)
}

fn some(folder: &str, files: &[File], progress: &mut Progress) -> Result<Vec<Change>, FolderFailure> {
    let paths: Vec<String> = files.iter().map(|file| file.path.clone()).collect();
    let mut songs = Vec::new();
    for (path, file) in paths.iter().zip(audio_files::describe(folder, &paths)?) {
        let Some(file) = file else { continue };
        if let Some(tags) = file.tags {
            progress.ready += 1;
            songs.push(song(folder, path, &file.stamp, tags.title));
        } else {
            progress.unreadable += 1;
        }
    }
    Ok(songs)
}

fn read(folder: &str) -> Result<Progress, FolderFailure> {
    let mut progress = Progress {
        ready: 0,
        waiting: 0,
        unreadable: 0,
        problem: None,
    };
    let write = |changes: &[Change]| records::write(changes).map_err(FolderFailure::Refused);
    let mut walk = folders::walk(folder, &ENDINGS)?;
    write(&[records::clear(SONGS, &format!("{folder}/"))])?;
    loop {
        let files = walk.next_files()?;
        if files.is_empty() {
            return Ok(progress);
        }
        for files in files.chunks(MOST_AT_ONCE) {
            write(&some(folder, files, &mut progress)?)?;
        }
    }
}

impl Plugin for HelloFolder {
    fn start(&self) -> Result<Contributions, String> {
        Ok(Contributions {
            schedules: vec![Schedule {
                name: "read".to_owned(),
                every_seconds: 3_600,
            }],
            ..Contributions::default()
        })
    }

    fn tick(&self, _schedule: &str) -> Result<(), String> {
        for folder in folders::chosen() {
            let progress = read(&folder.id).unwrap_or(Progress {
                ready: 0,
                waiting: 0,
                unreadable: 0,
                problem: Some(Problem::Unavailable),
            });
            folders::report(&folder.id, progress);
        }
        Ok(())
    }
}

fn parts(entry: &Entry) -> Option<[&str; 4]> {
    let mut parts = entry.value.splitn(4, '\n');
    Some([parts.next()?, parts.next()?, parts.next()?, parts.next()?])
}

fn item(entry: &Entry) -> Option<Item> {
    let [.., title] = parts(entry)?;
    Some(Item {
        id: entry.id.clone(),
        kind: Kind::Track,
        title: title.to_owned(),
    })
}

fn known(id: &str) -> Result<Entry, MusicFailure> {
    records::get(SONGS, &[id.to_owned()])
        .pop()
        .ok_or(MusicFailure::NotFound)
}

impl Music for HelloFolder {
    fn browse(&self, view: View, cursor: Option<&str>, limit: u32) -> Result<Page, MusicFailure> {
        if view != View::Tracks {
            return Err(MusicFailure::NotSupported);
        }
        let after = cursor.map(|id| known(id).map(|entry| entry.position())).transpose()?;
        let entries = records::page(SONGS, "", after.as_ref(), limit);
        let full = u32::try_from(entries.len()).is_ok_and(|length| length == limit);
        Ok(Page {
            next: entries.last().filter(|_| full).map(|entry| entry.id.clone()),
            items: entries.iter().filter_map(item).collect(),
        })
    }

    fn find(&self, id: &str) -> Result<Item, MusicFailure> {
        item(&known(id)?).ok_or(MusicFailure::NotFound)
    }
}

struct Song {
    info: AudioInfo,
    file: Opened,
}

impl Track for Song {
    fn info(&self) -> AudioInfo {
        self.info.clone()
    }

    fn next(&mut self) -> Result<Option<Vec<u8>>, MusicFailure> {
        Ok(self.file.read()?)
    }
}

impl Stream for HelloFolder {
    fn open(&self, track: &str, offset: u64) -> Result<Box<dyn Track>, MusicFailure> {
        let entry = known(track)?;
        let [folder, path, stamp, _] = parts(&entry).ok_or(MusicFailure::NotFound)?;
        let file = folders::open(folder, path, stamp, offset)?;
        let format = match path
            .rsplit_once('.')
            .map(|(_, ending)| ending.to_lowercase())
            .as_deref()
        {
            Some("flac") => AudioFormat::Flac,
            Some("wav") => AudioFormat::Wav,
            _ => AudioFormat::Mp3,
        };
        let info = AudioInfo {
            format,
            length: file.size(),
            version: Some(sha256::hex(stamp.as_bytes())),
        };
        Ok(Box::new(Song { info, file }))
    }
}

wordperch_plugin::export!(HelloFolder, music, stream);

#[cfg(test)]
mod tests {
    use wordperch_plugin::audio_files::{FileFormat, Tags};
    use wordperch_plugin::music::{MusicFailure, View};
    use wordperch_plugin::test_host::{TestFolder, TestHost};

    use super::HelloFolder;

    fn tags(title: &str) -> Tags {
        Tags {
            format: FileFormat::Wav,
            seconds: Some(3),
            title: Some(title.to_owned()),
            artist: None,
            album: None,
            album_artist: None,
            disc: None,
            number: None,
            year: None,
            genre: None,
        }
    }

    fn host() -> TestHost<HelloFolder> {
        let folder = TestFolder::new("songs", "Songs")
            .with_song("b.wav", "1", b"the tide", tags("Tide"))
            .with_song("a/c.wav", "2", b"the fog", tags("Fog"))
            .with_file("broken.wav", "3", b"not a song");
        let host = TestHost::new(include_str!("../plugin.json")).with_folder(folder);
        host.tick("read").expect("a look at the folder");
        host
    }

    wordperch_plugin::background_music_contract!(host, stream);

    #[test]
    fn a_file_that_is_not_a_song_is_told_and_not_listed() {
        let host = host();
        let page = host.listener("mara").browse(View::Tracks, None, 50).expect("songs");
        let titles: Vec<&str> = page.items.iter().map(|item| item.title.as_str()).collect();
        assert_eq!(titles, ["Fog", "Tide"]);
        assert_eq!(
            host.progress("songs").map(|told| (told.ready, told.unreadable)),
            Some((2, 1))
        );
    }

    #[test]
    fn a_folder_taken_away_can_no_longer_be_read() {
        let host = host();
        let page = host.listener("mara").browse(View::Tracks, None, 1).expect("songs");
        let first = page.items.first().expect("a song").id.clone();
        host.remove_folder("songs");
        assert_eq!(
            host.listener("mara").open(&first, 0).err(),
            Some(MusicFailure::NotFound)
        );
    }
}
