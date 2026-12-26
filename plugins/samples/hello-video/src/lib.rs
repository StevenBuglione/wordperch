use wordperch_plugin::draft::video::{
    ClipKind, FILE, FilePlace, Item, Kind, Listed, Listing, MOST_LISTED, Section, Version, Video, VideoFailure,
    VideoFile,
};
use wordperch_plugin::folders::{self, FolderFailure, Problem, Progress};
use wordperch_plugin::records::{self, Change, Entry};
use wordperch_plugin::{Contributions, Plugin, Schedule, sha256};

const FILES: &str = "files";
const TRAILER: &str = "-trailer.mp4";

#[derive(Default)]
struct HelloVideo;

fn id(folder: &str, path: &str) -> String {
    sha256::hex(format!("{folder}/{path}").as_bytes())
}

fn kept(folder: &str, path: &str, stamp: &str) -> Change {
    let entry = Entry {
        id: id(folder, path),
        order: format!("{folder}/{path}"),
        words: String::new(),
        value: [folder, stamp, path].join("\n"),
    };
    records::put(FILES, entry)
}

fn read(folder: &str) -> Result<u32, FolderFailure> {
    let write = |changes: &[Change]| records::write(changes).map_err(FolderFailure::Refused);
    let mut walk = folders::walk(folder, &["mp4"])?;
    write(&[records::clear(FILES, &format!("{folder}/"))])?;
    let mut ready = 0;
    loop {
        let files = walk.next_files()?;
        if files.is_empty() {
            return Ok(ready);
        }
        ready += u32::try_from(files.len()).unwrap_or(u32::MAX);
        let changes: Vec<Change> = files.iter().map(|file| kept(folder, &file.path, &file.stamp)).collect();
        write(&changes)?;
    }
}

impl Plugin for HelloVideo {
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
            let found = read(&folder.id);
            let progress = Progress {
                ready: *found.as_ref().unwrap_or(&0),
                waiting: 0,
                unreadable: 0,
                problem: found.err().map(|_| Problem::Unavailable),
            };
            folders::report(&folder.id, progress);
        }
        Ok(())
    }
}

fn parts(entry: &Entry) -> Option<(&str, &str, &str)> {
    let mut parts = entry.value.splitn(3, '\n');
    Some((parts.next()?, parts.next()?, parts.next()?))
}

fn item(entry: &Entry) -> Option<Item> {
    let (folder, stamp, path) = parts(entry)?;
    let trailer_of = path.strip_suffix(TRAILER);
    let name = trailer_of.unwrap_or_else(|| path.trim_end_matches(".mp4"));
    let name = name.rsplit('/').next().unwrap_or(name);
    let (title, year) = name.split_once(" (").unwrap_or((name, ""));
    Some(Item {
        id: entry.id.clone(),
        revision: sha256::hex(stamp.as_bytes()),
        kind: trailer_of.map_or(Kind::Film, |_| Kind::Clip),
        title: title.to_owned(),
        sort_title: None,
        parent: trailer_of.map(|film| id(folder, &format!("{film}.mp4"))),
        number: None,
        number_end: None,
        clip: trailer_of.map(|_| ClipKind::Trailer),
        year: year.trim_end_matches(')').parse().ok(),
        added_at: None,
        section: Some(folder.to_owned()),
        identifiers: Vec::new(),
        minimum_age: None,
        versions: vec![Version {
            id: "file".to_owned(),
            name: None,
            way: FILE.to_owned(),
        }],
    })
}

impl Video for HelloVideo {
    fn sections(&self) -> Result<Vec<Section>, VideoFailure> {
        let sections = folders::chosen().into_iter().map(|folder| Section {
            id: folder.id,
            name: folder.name,
        });
        Ok(sections.collect())
    }

    fn catalogue(&self, after: Option<&str>) -> Result<Listing, VideoFailure> {
        let after = after.and_then(|id| records::get(FILES, &[id.to_owned()]).pop());
        let after = after.map(|entry| entry.position());
        let limit = u32::try_from(MOST_LISTED).unwrap_or(u32::MAX);
        let entries = records::page(FILES, "", after.as_ref(), limit);
        Ok(Listing {
            after: entries
                .last()
                .filter(|_| entries.len() == MOST_LISTED)
                .map(|entry| entry.id.clone()),
            rows: entries
                .iter()
                .filter_map(item)
                .map(|item| Listed {
                    id: item.id,
                    revision: item.revision,
                })
                .collect(),
        })
    }

    fn items(&self, ids: &[String]) -> Result<Vec<Item>, VideoFailure> {
        Ok(records::get(FILES, ids).iter().filter_map(item).collect())
    }
}

impl VideoFile for HelloVideo {
    fn file(&self, item: &str, _version: &str) -> Result<FilePlace, VideoFailure> {
        let entry = records::get(FILES, &[item.to_owned()])
            .pop()
            .ok_or(VideoFailure::NotFound)?;
        let (folder, stamp, path) = parts(&entry).ok_or(VideoFailure::NotFound)?;
        Ok(FilePlace {
            folder: folder.to_owned(),
            path: path.to_owned(),
            stamp: stamp.to_owned(),
        })
    }
}

wordperch_plugin::export!(HelloVideo, video, file);

#[cfg(test)]
mod tests {
    use wordperch_plugin::draft::video::Kind;
    use wordperch_plugin::test_host::{TestFolder, TestHost};

    use super::HelloVideo;

    fn host() -> TestHost<HelloVideo> {
        let folder = TestFolder::new("films", "Films")
            .with_file("The Lamp Room (2021).mp4", "1", b"a film")
            .with_file("The Lamp Room (2021)-trailer.mp4", "2", b"a trailer")
            .with_file("notes.txt", "3", b"not a film");
        let host = TestHost::new(include_str!("../plugin.json")).with_folder(folder);
        host.tick("read").expect("a look at the folder");
        host
    }

    wordperch_plugin::video_contract!(host, file);

    #[test]
    fn a_trailer_belongs_to_the_film_beside_it() {
        let host = host();
        let rows = host.catalogue(None).expect("a list").rows;
        let ids: Vec<String> = rows.into_iter().map(|row| row.id).collect();
        let items = host.items(&ids).expect("the items");
        let film = items.iter().find(|item| item.kind == Kind::Film).expect("the film");
        let clip = items.iter().find(|item| item.kind == Kind::Clip).expect("the trailer");
        assert_eq!((film.title.as_str(), film.year), ("The Lamp Room", Some(2021)));
        assert_eq!(clip.parent.as_ref(), Some(&film.id));
        assert_eq!(items.len(), 2);
    }
}
