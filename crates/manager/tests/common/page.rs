use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead as _, BufReader, Write as _};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use wordperch_manager::releases::{Blocked, List, make};
use wordperch_testkit::registry::Registry;

use super::{Build, Home};

const MOVED: &[u8] = b"moved to ";

type Files = Arc<Mutex<BTreeMap<String, Vec<u8>>>>;

pub(crate) struct Page {
    address: SocketAddr,
    files: Files,
    heard: Arc<Mutex<Vec<String>>>,
}

fn answer(stream: &TcpStream, files: &Files, heard: &Mutex<Vec<String>>) -> Option<()> {
    let mut asked = String::new();
    let mut lines = BufReader::new(stream);
    while !asked.ends_with("\r\n\r\n") {
        if lines.read_line(&mut asked).ok()? == 0 {
            return None;
        }
    }
    let path = asked.split(' ').nth(1)?.to_owned();
    heard.lock().unwrap_or_else(PoisonError::into_inner).push(asked);
    let found = files.lock().unwrap_or_else(PoisonError::into_inner).get(&path).cloned();
    let mut stream = stream;
    let (status, body) = match found {
        None => ("404 Not Found".to_owned(), Vec::new()),
        Some(body) => match body.strip_prefix(MOVED) {
            None => ("200 OK".to_owned(), body),
            Some(to) => (
                format!("302 Found\r\nLocation: {}", String::from_utf8_lossy(to)),
                Vec::new(),
            ),
        },
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .ok()?;
    stream.write_all(&body).ok()
}

impl Page {
    pub(crate) fn open() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let page = Self {
            address: listener.local_addr().unwrap(),
            files: Arc::default(),
            heard: Arc::default(),
        };
        let (files, heard) = (Arc::clone(&page.files), Arc::clone(&page.heard));
        std::thread::spawn(move || {
            for stream in listener.incoming().filter_map(Result::ok) {
                answer(&stream, &files, &heard);
            }
        });
        page
    }

    pub(crate) fn address(&self) -> String {
        format!("http://{}/downloads/", self.address)
    }

    pub(crate) fn host(&self) -> String {
        self.address.to_string()
    }

    pub(crate) fn heard(&self) -> Vec<String> {
        std::mem::take(&mut *self.heard.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub(crate) fn puts(&self, path: &str, bytes: Vec<u8>) {
        let mut files = self.files.lock().unwrap_or_else(PoisonError::into_inner);
        files.insert(path.to_owned(), bytes);
    }

    pub(crate) fn file(&self, path: &str) -> Vec<u8> {
        self.files.lock().unwrap_or_else(PoisonError::into_inner)[path].clone()
    }

    pub(crate) fn takes_away(&self, path: &str) {
        self.files.lock().unwrap_or_else(PoisonError::into_inner).remove(path);
    }

    pub(crate) fn moves(&self, from: &str, to: &str) {
        self.puts(to, self.file(from));
        self.puts(from, [MOVED, to.as_bytes()].concat());
    }

    pub(crate) fn lists(&self, list: &List, keys: &Registry) {
        let text = serde_json::to_vec(list).unwrap();
        self.puts("/downloads/releases.json.sigstore", keys.signature(&text).unwrap());
        self.puts("/downloads/releases.json", text);
    }

    pub(crate) fn publishes(&self, home: &Home, builds: &[Build], number: u64, blocked: Vec<Blocked>) -> List {
        let mut bundles = Vec::new();
        for build in builds {
            let made = home.path(&format!("signed-{}.tar", build.number));
            let bundle = if made.exists() { made } else { home.signed(build) };
            let name = bundle.file_name().unwrap().to_str().unwrap();
            self.puts(&format!("/v0.1.0/{name}"), fs::read(&bundle).unwrap());
            bundles.push(bundle);
        }
        let mut list = make(&bundles, "../v0.1.0", &home.key(), None::<&Path>, None).unwrap();
        list.number = number;
        list.blocked = blocked;
        self.lists(&list, &home.keys);
        list
    }
}
