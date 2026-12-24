use wordperch_plugin::audio_files;
use wordperch_plugin::folders::{self, FolderFailure, Problem, Progress};
use wordperch_plugin::records::{self, Change, Entry};
use wordperch_plugin::{Access, Contributions, Plugin, Request, Response, Router, Schedule};

const LIMIT: usize = 1024 * 1024;
const LOOKS: &str = "looks";
const CROWD: usize = 64;
#[cfg(test)]
const REFUSED: &str = concat!(
    r#"["An entry's order is limited to 4000 characters.","#,
    r#""An entry's words is limited to 2000 characters.","#,
    r#""An entry's value is limited to 16000 characters.","#,
    r#""Names and ids are 1 to 200 characters.","At most 5000 changes are made at once.",""]"#
);

#[derive(Default)]
struct FolderLab;

fn named(failure: FolderFailure) -> String {
    match failure {
        FolderFailure::Refused(reason) => format!("refused: {reason}"),
        FolderFailure::Unavailable => "unavailable".into(),
        FolderFailure::NotFound => "not found".into(),
        FolderFailure::Changed => "changed".into(),
        FolderFailure::TooLarge => "too large".into(),
        FolderFailure::ReaderUnavailable => "reader unavailable".into(),
    }
}

fn walked(folder: &str) -> Result<(Vec<String>, u32), FolderFailure> {
    let mut walk = folders::walk(folder, &["wav", "txt"])?;
    let mut paths = Vec::new();
    loop {
        let page = walk.next_files()?;
        if page.is_empty() {
            return Ok((paths, walk.skipped()));
        }
        paths.extend(page.into_iter().map(|file| file.path));
    }
}

fn opened(folder: &str, path: &str, stamp: Option<&str>, offset: u64) -> Result<String, FolderFailure> {
    let stamp = stamp.map_or_else(
        || folders::stat(folder, path).map(|file| file.stamp),
        |stamp| Ok(stamp.to_owned()),
    )?;
    let mut file = folders::open(folder, path, &stamp, offset)?;
    let bytes = file.all(LIMIT)?;
    Ok(format!("{} {}", file.size(), String::from_utf8_lossy(&bytes)))
}

fn crowd(folder: &str, path: &str) -> Result<usize, FolderFailure> {
    let stamp = folders::stat(folder, path)?.stamp;
    let mut held = Vec::new();
    while held.len() < CROWD {
        match folders::open(folder, path, &stamp, 0) {
            Ok(file) => held.push(file),
            Err(FolderFailure::Refused(_)) => break,
            Err(failure) => return Err(failure),
        }
    }
    Ok(held.len())
}

fn entry(id: &str, order: &str, words: &str) -> Entry {
    Entry {
        id: id.to_owned(),
        order: order.to_owned(),
        words: words.to_owned(),
        value: String::new(),
    }
}

fn ids(entries: Vec<Entry>) -> Vec<String> {
    entries.into_iter().map(|entry| entry.id).collect()
}

fn kept() -> Result<Vec<Vec<String>>, String> {
    let list = "shelf";
    records::write(&[
        records::put(list, entry("2", "a/2", "tide harbour")),
        records::put(list, entry("1", "a/1", "fog harbour")),
        records::put(list, entry("3", "a/2", "lamp")),
        records::put(list, entry("4", "b/1", "harbour 100%")),
        records::put("other", entry("9", "a/1", "harbour")),
    ])?;
    let first = records::page(list, "a/", None, 2);
    let after = first.last().map(Entry::position);
    let rest = records::page(list, "a/", after.as_ref(), 2);
    let mut told = vec![ids(first), ids(rest)];
    told.push(ids(records::search(list, "HARBOUR", 1, 2)));
    told.push(ids(records::search(list, "harbour fog", 0, 9)));
    told.push(ids(records::search(list, "_", 0, 9)));
    told.push(ids(records::search(list, "%", 0, 9)));
    told.push(ids(records::get(
        list,
        &["4".to_owned(), "missing".to_owned(), "1".to_owned()],
    )));
    let refused = records::write(&[records::delete(list, "1"), records::put(list, entry("", "", ""))]);
    told.push(vec![refused.err().unwrap_or_default()]);
    records::write(&[records::clear(list, "a/"), records::delete("other", "9")])?;
    told.push(ids(records::page(list, "", None, 9)));
    told.push(ids(records::page("other", "", None, 9)));
    Ok(told)
}

fn refusals() -> Vec<String> {
    let large = |order: usize, words: usize, value: usize| {
        let entry = Entry {
            id: "x".into(),
            order: "o".repeat(order),
            words: "w".repeat(words),
            value: "v".repeat(value),
        };
        records::put("shelf", entry)
    };
    let many: Vec<Change> = (0..5_001).map(|_| records::delete("shelf", "x")).collect();
    let tries: [&[Change]; 6] = [
        &[large(4_001, 0, 0)],
        &[large(0, 2_001, 0)],
        &[large(0, 0, 16_001)],
        &[records::delete("", "x")],
        &many,
        &[large(4_000, 2_000, 16_000)],
    ];
    tries
        .map(|changes| records::write(changes).err().unwrap_or_default())
        .to_vec()
}

impl FolderLab {
    fn routes() -> Router<Self> {
        Router::new()
            .get("chosen", Access::Reader, |_, _| {
                let chosen = folders::chosen().into_iter().map(|folder| (folder.id, folder.name));
                Ok(Response::ok(&chosen.collect::<Vec<_>>()))
            })
            .get("walk", Access::Reader, |_, request| {
                Ok(Response::ok(&walked(asked(request, "folder")).map_err(named)))
            })
            .get("open", Access::Reader, |_, request| {
                let offset = asked(request, "offset").parse().unwrap_or(0);
                let stamp = request.query_value("stamp");
                let read = opened(asked(request, "folder"), asked(request, "path"), stamp, offset);
                Ok(Response::ok(&read.unwrap_or_else(named)))
            })
            .get("crowd", Access::Reader, |_, request| {
                let held = crowd(asked(request, "folder"), asked(request, "path"));
                Ok(Response::ok(&held.map_err(named)))
            })
            .get("describe", Access::Reader, |_, request| {
                let count = asked(request, "count").parse().unwrap_or(1);
                let paths = vec![asked(request, "path").to_owned(); count];
                let read = audio_files::describe(asked(request, "folder"), &paths).map(|files| {
                    let titles = files.into_iter().flatten().map(|file| file.tags.map(|tags| tags.title));
                    titles.collect::<Vec<_>>()
                });
                Ok(Response::ok(&read.map_err(named)))
            })
            .get("cover", Access::Reader, |_, request| {
                let (folder, path) = (asked(request, "folder"), asked(request, "path"));
                let cover = folders::stat(folder, path)
                    .and_then(|file| audio_files::cover(folder, path, &file.stamp, 300))
                    .map(|cover| cover.map(|bytes| bytes.len()));
                Ok(Response::ok(&cover.map_err(named)))
            })
            .get("kept", Access::Reader, |_, _| Ok(Response::ok(&kept()?)))
            .get("refusals", Access::Reader, |_, _| Ok(Response::ok(&refusals())))
            .get("looks", Access::Reader, |_, _| {
                Ok(Response::ok(&records::page(LOOKS, "", None, 100).len()))
            })
    }
}

fn asked<'a>(request: &'a Request, name: &str) -> &'a str {
    request.query_value(name).unwrap_or_default()
}

impl Plugin for FolderLab {
    fn start(&self) -> Result<Contributions, String> {
        let contributions = Contributions {
            schedules: vec![Schedule {
                name: "look".to_owned(),
                every_seconds: 3_600,
            }],
            ..Contributions::default()
        };
        Ok(contributions.routes(&Self::routes()))
    }

    fn handle(&self, request: Request) -> Result<Response, String> {
        Self::routes().handle(self, request)
    }

    fn tick(&self, _schedule: &str) -> Result<(), String> {
        let looks = u32::try_from(records::page(LOOKS, "", None, 100).len()).unwrap_or(u32::MAX);
        records::write(&[records::put(LOOKS, entry(&looks.to_string(), "", ""))])?;
        for folder in folders::chosen() {
            let progress = Progress {
                ready: looks,
                waiting: u32::from(looks < 2),
                unreadable: 0,
                problem: (looks > 2).then_some(Problem::Empty),
            };
            folders::report(&folder.id, progress);
        }
        Ok(())
    }
}

wordperch_plugin::export!(FolderLab);

#[cfg(test)]
mod tests {
    use wordperch_plugin::test_host::{TestFolder, TestHost};
    use wordperch_plugin::{Caller, Method};

    use super::{FolderFailure, FolderLab, folders};

    fn host() -> TestHost<FolderLab> {
        let folder = TestFolder::new("f", "Lab").with_file("a/b.txt", "1", b"words");
        TestHost::new(include_str!("../plugin.json")).with_folder(folder)
    }

    fn body(host: &TestHost<FolderLab>, path: &str) -> String {
        let answer = host.call(&Caller::reader("r1"), Method::Get, path).unwrap();
        answer.body.unwrap()
    }

    #[test]
    fn the_test_host_keeps_records_as_the_server_does() {
        let host = host();
        assert_eq!(
            body(&host, "kept"),
            r#"[["1","2"],["3"],["2","4"],["1"],[],["4"],["4","1"],["Names and ids are 1 to 200 characters."],["4"],[]]"#
        );
        assert_eq!(body(&host, "refusals"), super::REFUSED);
    }

    #[test]
    fn the_test_host_reads_folders_as_the_server_does() {
        let host = host();
        assert_eq!(body(&host, "walk?folder=f"), r#"{"Ok":[["a/b.txt"],0]}"#);
        assert_eq!(body(&host, "open?folder=f&path=a/b.txt&offset=2"), r#""5 rds""#);
        assert_eq!(body(&host, "open?folder=f&path=a/b.txt&stamp=0"), r#""changed""#);
        assert_eq!(body(&host, "open?folder=g&path=a/b.txt"), r#""not found""#);
        assert_eq!(body(&host, "crowd?folder=f&path=a/b.txt"), r#"{"Ok":8}"#);
        assert_eq!(body(&host, "crowd?folder=f&path=a/b.txt"), r#"{"Ok":8}"#);
    }

    #[test]
    fn a_closed_file_or_walk_frees_its_place() {
        host().run(None, || {
            let open = || folders::open("f", "a/b.txt", "1", 0);
            let walk = || folders::walk("f", &["txt"]);
            let walking = walk().unwrap();
            let mut files: Vec<_> = (1..8).map(|_| open().unwrap()).collect();
            assert!(matches!(open(), Err(FolderFailure::Refused(_))));
            drop(walking);
            files.push(open().unwrap());
            assert!(matches!(walk(), Err(FolderFailure::Refused(_))));
            files.pop();
            assert!(walk().is_ok());
        });
    }
}
