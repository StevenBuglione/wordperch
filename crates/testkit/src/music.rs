use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;
pub use wordperch_music_api::contract::Provider;
use wordperch_music_api::contract::{ALBUM, ARTIST, GENRE, PLAYLIST, SONGS, Song, Trouble, YEAR, wav};

use crate::speech::request;

pub const KEY: &str = "synthetic-music-key";
pub const QUIET: &str = "quiet";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n synthetic cover";
pub const SPEAKERS: [(&str, &str); 2] = [("study", "Study"), ("kitchen", "Kitchen")];
const PART: usize = 16 * 1024;

#[derive(Debug, Default)]
struct Player {
    playlist: Option<String>,
    playing: bool,
    settings: HashMap<String, Value>,
}

#[derive(Debug, Default)]
struct State {
    trouble: Mutex<Option<Trouble>>,
    players: Mutex<HashMap<String, Player>>,
    lost: Mutex<Vec<String>>,
    open: AtomicUsize,
    asked: AtomicUsize,
    heard: Mutex<Vec<String>>,
}

#[derive(Debug)]
pub struct MusicService {
    address: String,
    state: Arc<State>,
    serving: JoinHandle<()>,
}

struct Listening<'a>(&'a AtomicUsize);

impl Drop for Listening<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

struct Answer {
    status: u16,
    kind: &'static str,
    headers: String,
    body: Vec<u8>,
    audio: bool,
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

impl MusicService {
    pub async fn start() -> std::io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = format!("http://{}", listener.local_addr()?);
        let state = Arc::new(State::default());
        let serving = tokio::spawn(accept(listener, Arc::clone(&state)));
        Ok(Self {
            address,
            state,
            serving,
        })
    }

    pub fn address(&self) -> &str {
        &self.address
    }

    pub fn brings_back_playing(&self, destination: &str) {
        held(&self.state.lost).retain(|lost| lost != destination);
        let mut players = held(&self.state.players);
        let player = players.entry(destination.to_owned()).or_default();
        player.playlist = Some(QUIET.to_owned());
        player.playing = true;
    }

    pub fn heard(&self) -> Vec<String> {
        held(&self.state.heard).clone()
    }

    pub fn is_well(&self) {
        *held(&self.state.trouble) = None;
    }
}

impl Drop for MusicService {
    fn drop(&mut self) {
        self.serving.abort();
    }
}

impl Provider for MusicService {
    fn suffers(&self, trouble: Trouble) -> bool {
        *held(&self.state.trouble) = Some(trouble);
        true
    }

    fn listeners(&self) -> usize {
        self.state.open.load(Ordering::SeqCst)
    }

    fn asked(&self) -> usize {
        self.state.asked.load(Ordering::SeqCst)
    }

    fn loses(&self, destination: &str) {
        held(&self.state.lost).push(destination.to_owned());
        held(&self.state.players).remove(destination);
    }

    fn plays_at(&self, destination: &str) -> bool {
        let players = held(&self.state.players);
        players.get(destination).is_some_and(|player| player.playing)
    }
}

async fn accept(listener: TcpListener, state: Arc<State>) {
    while let Ok((stream, _)) = listener.accept().await {
        drop(tokio::spawn(Arc::clone(&state).serve(stream)));
    }
}

fn data(status: u16, body: &Value) -> Answer {
    Answer {
        status,
        kind: "application/json",
        headers: String::new(),
        body: body.to_string().into_bytes(),
        audio: false,
    }
}

fn missing() -> Answer {
    data(404, &json!({}))
}

fn track(song: &Song) -> Value {
    json!({"path": format!("tracks/{}", song.id), "title": song.title})
}

fn album() -> Value {
    json!({"path": "albums/harbour", "title": ALBUM})
}

fn playlist() -> Value {
    json!({"path": "playlists/evening", "id": "evening", "title": PLAYLIST})
}

fn quiet() -> Value {
    json!({"path": format!("playlists/{QUIET}"), "id": QUIET, "title": "Quiet"})
}

fn decoded(text: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = text.bytes();
    while let Some(byte) = rest.next() {
        if byte == b'%' {
            let code: String = rest.by_ref().take(2).map(char::from).collect();
            bytes.push(u8::from_str_radix(&code, 16).unwrap_or(b'?'));
        } else {
            bytes.push(byte);
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn listed(items: &[Value], query: &HashMap<&str, String>) -> Answer {
    let number = |name: &str| query.get(name).and_then(|text| text.parse::<usize>().ok());
    let (after, limit) = (number("after").unwrap_or(0), number("limit").unwrap_or(50));
    let shown: Vec<&Value> = items.iter().skip(after).take(limit).collect();
    let end = after + shown.len();
    let next = (end < items.len()).then(|| end.to_string());
    data(200, &json!({"items": shown, "playlists": shown, "next": next}))
}

fn described(ids: &str) -> Answer {
    let details: Vec<Value> = ids
        .split(',')
        .filter(|id| *id == "evening")
        .map(|id| json!({"id": id, "artist": ARTIST, "seconds": SONGS.len() * 3, "year": YEAR, "genre": GENRE}))
        .collect();
    data(200, &json!({"details": details}))
}

fn found(words: &str) -> Vec<Value> {
    let words = words.to_lowercase();
    let mut all = vec![album(), playlist()];
    all.extend(SONGS.iter().map(track));
    all.retain(|item| {
        let title = item.get("title").and_then(Value::as_str).unwrap_or_default();
        title.to_lowercase().contains(&words)
    });
    all
}

fn audio(song: &Song, head: &str) -> Answer {
    let whole = wav(song);
    let length = whole.len();
    let from = head
        .lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("range"))
        .and_then(|(_, value)| {
            value
                .trim()
                .strip_prefix("bytes=")?
                .strip_suffix('-')?
                .parse::<usize>()
                .ok()
        });
    let (status, headers, body) = match from {
        None => (200, String::new(), whole),
        Some(from) if from >= length => {
            return Answer {
                headers: format!("Content-Range: bytes */{length}\r\n"),
                ..data(416, &json!({}))
            };
        }
        Some(from) => (
            206,
            format!("Content-Range: bytes {from}-{}/{length}\r\n", length - 1),
            whole.into_iter().skip(from).collect(),
        ),
    };
    Answer {
        status,
        kind: "audio/wav",
        headers,
        body,
        audio: true,
    }
}

impl State {
    fn answer(&self, head: &str, body: &str) -> Answer {
        if !head.contains(&format!("Bearer {KEY}")) {
            return data(401, &json!({}));
        }
        if let Some(trouble) = *held(&self.trouble) {
            let status = match trouble {
                Trouble::SignedOut => 401,
                Trouble::Busy => 429,
                Trouble::Down => 503,
                Trouble::MusicGone => 404,
            };
            return data(status, &json!({}));
        }
        let mut words = head.split(' ');
        let (method, target) = (words.next().unwrap_or_default(), words.next().unwrap_or_default());
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let query: HashMap<&str, String> = query
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .map(|(name, value)| (name, decoded(value)))
            .collect();
        let songs: Vec<Value> = SONGS.iter().map(track).collect();
        let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
        match (method, parts.as_slice()) {
            ("GET", ["v1", "albums"]) => listed(&[album()], &query),
            ("GET", ["v1", "playlists"]) => listed(&[playlist()], &query),
            ("GET", ["v1", "tracks"] | ["v1", "albums", "harbour", "tracks"]) => listed(&songs, &query),
            ("GET", ["v1", "playlists", "evening", "tracks"]) => {
                listed(&songs.into_iter().rev().collect::<Vec<_>>(), &query)
            }
            ("GET", ["v1", "search"]) => listed(&found(query.get("words").map_or("", String::as_str)), &query),
            ("GET", ["v1", "albums", "harbour"]) => data(200, &album()),
            ("GET", ["v1", "playlists", "evening"]) => data(200, &playlist()),
            ("GET", ["v1", "playlists", QUIET]) => data(200, &quiet()),
            ("GET", ["v1", "tracks", id]) => SONGS
                .iter()
                .find(|song| song.id == *id)
                .map_or_else(missing, |song| data(200, &track(song))),
            ("GET", ["v1", "tracks", id, "audio"]) => SONGS
                .iter()
                .find(|song| song.id == *id)
                .map_or_else(missing, |song| audio(song, head)),
            ("GET", ["v1", "details"]) => described(query.get("ids").map_or("", String::as_str)),
            ("GET", ["v1", "art", "evening"]) => Answer {
                kind: "image/png",
                body: PNG.to_vec(),
                ..data(200, &json!({}))
            },
            ("GET", ["v1", "speakers"]) => self.speakers(),
            (_, ["v1", "speakers", id]) if !self.present(id) => missing(),
            ("GET", ["v1", "player" | "speakers", ..]) => self.playing(parts.last().copied().unwrap_or_default()),
            ("POST", ["v1", "player" | "speakers", ..]) => self.told(parts.last().copied().unwrap_or_default(), body),
            _ => missing(),
        }
    }

    fn present(&self, id: &str) -> bool {
        SPEAKERS.iter().any(|(speaker, _)| *speaker == id) && !held(&self.lost).iter().any(|lost| lost == id)
    }

    fn speakers(&self) -> Answer {
        let players = held(&self.players);
        let speakers: Vec<Value> = SPEAKERS
            .iter()
            .filter(|(id, _)| self.present(id))
            .map(|(id, name)| {
                let playing = players.get(*id).is_some_and(|player| player.playing);
                json!({"id": id, "name": name, "playing": playing})
            })
            .collect();
        data(200, &json!({"speakers": speakers}))
    }

    fn playing(&self, speaker: &str) -> Answer {
        let players = held(&self.players);
        let mut now = json!({"playing": false, "playlist": null, "position": null, "volume": 50, "repeat": "off", "shuffle": false});
        if let (Some(player), Some(now)) = (players.get(speaker), now.as_object_mut()) {
            now.insert("playing".to_owned(), player.playing.into());
            let chosen = player
                .playlist
                .as_deref()
                .map(|id| if id == QUIET { quiet() } else { playlist() });
            now.insert("playlist".to_owned(), chosen.into());
            now.extend(player.settings.clone());
        }
        data(200, &now)
    }

    fn told(&self, speaker: &str, body: &str) -> Answer {
        let message: Value = serde_json::from_str(body).unwrap_or_default();
        let mut players = held(&self.players);
        let player = players.entry(speaker.to_owned()).or_default();
        let action = message.get("do").and_then(Value::as_str).unwrap_or_default();
        match action {
            "play" => {
                let chosen = message.get("playlist").and_then(Value::as_str);
                player.playlist = chosen.map(str::to_owned);
                player.playing = true;
                player.settings.insert("position".to_owned(), 0.into());
            }
            "pause" => player.playing = false,
            "resume" => player.playing = player.playlist.is_some(),
            "seek" | "volume" | "repeat" | "shuffle" => {
                let name = if action == "seek" { "position" } else { action };
                let value = message.get(name).cloned().unwrap_or_default();
                player.settings.insert(name.to_owned(), value);
            }
            _ => {}
        }
        data(200, &json!({}))
    }

    async fn serve(self: Arc<Self>, mut stream: TcpStream) -> std::io::Result<()> {
        let (head, body) = request(&mut stream).await?;
        self.asked.fetch_add(1, Ordering::SeqCst);
        held(&self.heard).push(format!("{head}\n{body}"));
        let answer = self.answer(&head, &body);
        let _listening = answer.audio.then(|| {
            self.open.fetch_add(1, Ordering::SeqCst);
            Listening(&self.open)
        });
        let head = format!(
            "HTTP/1.1 {} Answer\r\nContent-Type: {}\r\nRetry-After: 7\r\nContent-Length: {}\r\n{}Connection: close\r\n\r\n",
            answer.status,
            answer.kind,
            answer.body.len(),
            answer.headers
        );
        stream.write_all(head.as_bytes()).await?;
        for part in answer.body.chunks(PART) {
            stream.write_all(part).await?;
        }
        let mut left = [0_u8; 1];
        stream.read(&mut left).await.map(drop)
    }
}
