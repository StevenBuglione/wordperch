use wordperch_testkit::book::epub;

use super::super::*;
use super::joined;

pub(super) const PATH: &str = "me/added-books";

pub(super) fn volume(title: &str, words: usize) -> Vec<u8> {
    let metadata = format!("<dc:title>{title}</dc:title><dc:creator>Mara Ellison</dc:creator>");
    epub(
        &metadata,
        &format!("The lamp of {title} is lit at dusk. ").repeat(words),
    )
}

pub(super) fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap_or_else(|| panic!("{name} in {value}"))
}

fn folder_size(folder: &Path) -> u64 {
    fs::read_dir(folder)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            let found = entry.metadata().unwrap();
            if found.is_dir() {
                folder_size(&entry.path())
            } else {
                found.len()
            }
        })
        .sum()
}

impl Server {
    fn announces(&self, reader: &str, key: &str, bytes: &[u8]) -> String {
        let file = json!({"key": key, "name": format!("{key}.epub"), "bytes": bytes.len()});
        let announced = self.ask("POST", PATH, Some(reader), Some(&file));
        assert_eq!(announced.status, 200, "{}", announced.body);
        text(&announced.body, "id").to_owned()
    }

    fn sends(&self, reader: &str, id: &str, from: usize, bytes: &[u8]) {
        let mut socket = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        socket.set_read_timeout(Some(PATIENCE)).unwrap();
        let head = format!(
            "PUT /api/v2/{PATH}/{id}/file?from={from} HTTP/1.1\r\nhost: 127.0.0.1:{port}\r\norigin: \
             http://127.0.0.1:{port}\r\ncookie: {reader}\r\ncontent-type: application/octet-stream\r\ncontent-length: \
             {}\r\nconnection: close\r\n\r\n",
            bytes.len(),
            port = self.port,
        );
        socket.write_all(head.as_bytes()).unwrap();
        socket.write_all(bytes).unwrap();
        let mut answer = String::new();
        socket.read_to_string(&mut answer).unwrap();
        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    }

    pub(super) fn adds_a_book(&self, reader: &str, key: &str, bytes: &[u8]) -> Value {
        let id = self.announces(reader, key, bytes);
        self.sends(reader, &id, 0, bytes);
        self.until("the file is read", || self.item(reader, &id)["state"] != "checking");
        let item = self.item(reader, &id);
        assert_eq!(item["state"], "added", "{item}");
        item
    }

    fn item(&self, reader: &str, id: &str) -> Value {
        self.ask("GET", &format!("{PATH}/{id}"), Some(reader), None).body
    }

    fn shelf(&self, reader: &str) -> Vec<(String, String)> {
        let books = self.ask("GET", "books", Some(reader), None);
        assert_eq!(books.status, 200, "{}", books.body);
        let mut titles = books.body["books"]
            .as_array()
            .unwrap()
            .iter()
            .map(|book| (text(book, "title").to_owned(), text(book, "id").to_owned()))
            .collect::<Vec<_>>();
        titles.sort();
        titles
    }

    fn opens_book(&self, reader: &str, book: &str) {
        let path = format!("books/{book}/prepare");
        self.until("the book opens", || {
            let reply = self.ask("POST", &path, Some(reader), Some(&json!({})));
            assert!([200, 202].contains(&reply.status), "{} {}", reply.status, reply.body);
            reply.status == 200
        });
    }
}

pub(super) fn brought_back(old: &Server, snapshot: &str) -> Server {
    Server::begun(plugin::BUILT.into(), |server| {
        fs::copy(old.root.join("key"), server.root.join("key")).unwrap();
        let state = server.state();
        let mut restore = server.command(&["backup", "restore", snapshot, state.to_str().unwrap()]);
        assert!(restore.status().unwrap().success());
        let (kept, originals) = (
            Path::new(snapshot).join("originals"),
            server.root.join("assets/originals"),
        );
        fs::create_dir_all(&originals).unwrap();
        for file in fs::read_dir(kept).unwrap() {
            let file = file.unwrap();
            fs::copy(file.path(), originals.join(file.file_name())).unwrap();
        }
    })
}

#[test]
fn added_books_come_back_on_an_empty_server_and_private_ones_stay_private() {
    let mut old = Server::begun(plugin::BUILT.into(), |_| {});
    let (bea, carl) = (joined(&old, "bea"), joined(&old, "carl"));
    let plain = old.root.join("before");
    assert!(
        old.command(&["backup", "create-with-originals", plain.to_str().unwrap()])
            .status()
            .unwrap()
            .success()
    );
    let (road, diary, half) = (
        volume("The Lantern Road", 20_000),
        volume("A Diary", 15_000),
        volume("Half", 400),
    );
    let shared = old.adds_a_book(&bea, "the-road", &road);
    let path = format!("{PATH}/{}/audience", text(&shared, "id"));
    let everyone = old.ask("PUT", &path, Some(&bea), Some(&json!({"audience": "everyone"})));
    assert_eq!(everyone.status, 200, "{}", everyone.body);
    let own = old.adds_a_book(&bea, "the-diary", &diary);
    let path = format!("{PATH}/{}/details/title", text(&own, "id"));
    let edited = old.ask("PUT", &path, Some(&bea), Some(&json!({"value": "My Diary"})));
    assert_eq!(edited.status, 200, "{}", edited.body);
    let open = old.announces(&bea, "half-way", &half);
    old.sends(&bea, &open, 0, &half[..100]);
    let (hers, his) = (old.shelf(&bea), old.shelf(&carl));
    assert_eq!((hers.len(), his.len()), (2, 1));
    old.stop();

    let snapshot = old.root.join("snapshot");
    let snapshot = snapshot.to_str().unwrap();
    assert!(
        old.command(&["backup", "create-with-originals", snapshot])
            .status()
            .unwrap()
            .success()
    );
    let grown = folder_size(Path::new(snapshot)) - folder_size(&plain);
    let books = u64::try_from(road.len() + diary.len()).unwrap();
    println!("two added books of {books} bytes make a backup {grown} bytes larger");
    assert!(
        (books..books + books / 5 + 200_000).contains(&grown),
        "{grown} for {books}"
    );

    let new = brought_back(&old, snapshot);
    let (bea, carl) = (new.signs_in("bea"), new.signs_in("carl"));
    assert_eq!((new.shelf(&bea), new.shelf(&carl)), (hers.clone(), his));
    for (title, book) in &hers {
        new.opens_book(&bea, book);
        let theirs = new.ask("GET", &format!("books/{book}"), Some(&carl), None).status;
        assert_eq!(theirs, if title == "My Diary" { 404 } else { 200 }, "{title}");
    }

    let item = new.item(&bea, &open);
    assert_eq!((&item["state"], &item["received"]), (&json!("uploading"), &json!(0)));
    new.sends(&bea, &open, 0, &half);
    new.until("the file is read", || new.item(&bea, &open)["state"] == "added");
    assert_eq!(new.shelf(&bea).len(), 3);
}
