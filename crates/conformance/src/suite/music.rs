use anyhow::{Context as _, ensure};
use reqwest::Method;
use serde_json::{Value, json};
use wordperch_testkit::music::{KEY, MusicService, Provider as _, QUIET};

use super::plugins::{install, owner, remove, tv};
use super::{Context, Scenario, refused, text};
use crate::client::{As, Client, Reply};
use crate::json::Lookup as _;

const ADMIN: &str = "/api/v2/admin/music";
const FOLDERS: &str = "/api/v2/admin/plugins/wordperch-music-files/folders";
const LOOK: &str = "/api/v2/admin/plugins/wordperch-music-files/look";
const FILES: &str = "wordperch-music-files";
const MINE: &str = "/api/v2/me/music";
const MINE_ON_TV: &str = "/api/v2/display/me/music";
const OWN: &str = "/api/v2/me/music/wordperch-music-files";
const REMOTE: &str = "/api/v2/me/music/hello-remote";
const TONES: usize = 6;

pub(super) fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "music folders and who may listen are the owner's to choose",
            run: refusals,
        },
        Scenario {
            name: "a reader hears the files in the owner's folders from any point",
            run: own_files,
        },
        Scenario {
            name: "a reader chooses music for a book and its chapters",
            run: chosen,
        },
        Scenario {
            name: "music on a speaker starts only where and when its reader says",
            run: elsewhere,
        },
    ]
}

pub(super) fn quietly<'a>(cx: &Context<'a>, client: &'a Client) -> Context<'a> {
    Context {
        client,
        ..Context::new(cx.client, cx.descriptor, cx.server, cx.state, cx.shared, cx.scenario)
    }
}

fn refusals(cx: &Context<'_>) -> anyhow::Result<()> {
    let client = cx.client.unrecorded()?;
    let quiet = quietly(cx, &client);
    let none = client.get(As::Cookie(&owner(cx)), ADMIN)?.expect(200)?;
    ensure!(
        *none.json()? == json!({"sources": []}),
        "music without a plugin: {}",
        none.json()?
    );
    install(&quiet, FILES, FILES, &["folders:read", "storage"])?;
    let done = refused_without_the_owner(cx);
    remove(&quiet, FILES)?;
    done
}

fn refused_without_the_owner(cx: &Context<'_>) -> anyhow::Result<()> {
    let owner = owner(cx);
    let owner = As::Cookie(&owner);
    let readers = json!({"readers": []});
    let access = format!("{ADMIN}/sources/{FILES}/readers");
    for who in [As::Nobody, cx.reader()] {
        refused(&cx.client.get(who, ADMIN)?, 403, "owner_required")?;
        refused(
            &cx.client.post(who, FOLDERS, &json!({"directory": "Sound"}))?,
            403,
            "owner_required",
        )?;
        refused(
            &cx.client.delete(who, &format!("{FOLDERS}/missing"))?,
            403,
            "owner_required",
        )?;
        refused(&cx.client.get(who, FOLDERS)?, 403, "owner_required")?;
        refused(
            &cx.client.send(Method::POST, who, LOOK, None, &[])?,
            403,
            "owner_required",
        )?;
        refused(&cx.client.put(who, &access, &readers)?, 403, "owner_required")?;
    }
    let shown = cx.client.get(owner, FOLDERS)?.expect(200)?;
    ensure!(
        *shown.json()?.at("available") == json!(["Private", "Sound"]),
        "a link was offered as a folder: {}",
        shown.json()?
    );
    for directory in ["..", "/etc", "Linked", "Sound/../Private", "Missing"] {
        refused(
            &cx.client.post(owner, FOLDERS, &json!({"directory": directory}))?,
            422,
            "plugin_folder_unavailable",
        )?;
    }
    refused(
        &cx.client.delete(owner, &format!("{FOLDERS}/missing"))?,
        404,
        "plugin_folder_not_found",
    )?;
    refused(
        &cx.client
            .put(owner, &format!("{ADMIN}/sources/nowhere/readers"), &readers)?,
        404,
        "music_source_not_found",
    )?;
    ensure!(cx.client.get(As::Nobody, MINE)?.status == 401, "listed for nobody");
    let mine = cx.client.get(cx.reader(), MINE)?.expect(200)?;
    ensure!(*mine.json()? == json!({"sources": []}), "{}", mine.json()?);
    refused(
        &cx.client.get(cx.reader(), &format!("{OWN}/items?view=tracks"))?,
        404,
        "music_source_not_found",
    )
}

struct Listener<'a> {
    cx: &'a Context<'a>,
    client: Client,
    owner: String,
    me: String,
}

impl<'a> Listener<'a> {
    fn new(cx: &'a Context<'a>) -> anyhow::Result<Self> {
        let me = cx.client.get(cx.reader(), "/api/v2/me")?.expect(200)?;
        Ok(Self {
            cx,
            client: cx.client.unrecorded()?,
            owner: owner(cx),
            me: text(me.json()?, "id")?,
        })
    }

    fn may(&self, source: &str, readers: &[&str]) -> anyhow::Result<()> {
        let path = format!("{ADMIN}/sources/{source}/readers");
        let body = json!({"readers": readers});
        self.client.put(As::Cookie(&self.owner), &path, &body)?.expect(200)?;
        Ok(())
    }

    fn with_files(&self) -> anyhow::Result<String> {
        let owner = As::Cookie(&self.owner);
        install(
            &quietly(self.cx, &self.client),
            FILES,
            FILES,
            &["folders:read", "storage"],
        )?;
        let added = self.client.post(owner, FOLDERS, &json!({"directory": "Sound"}))?;
        let folder = text(added.expect(200)?.json()?.at("folders").at(0), "id")?;
        self.client.wait_for(owner, FOLDERS, 60, |reply| {
            reply.json().is_ok_and(|shown| {
                let folder = shown.at("folders").at(0);
                folder.at("ready") == TONES && folder.at("waiting") == 0 && !folder.at("lookedAt").is_null()
            })
        })?;
        self.may(FILES, &[&self.me])?;
        Ok(folder)
    }

    fn removes(&self, folder: &str) -> anyhow::Result<()> {
        self.may(FILES, &[])?;
        let path = format!("{FOLDERS}/{folder}");
        self.client.delete(As::Cookie(&self.owner), &path)?.expect(200)?;
        remove(&quietly(self.cx, &self.client), FILES)
    }

    fn get(&self, path: &str) -> anyhow::Result<Reply> {
        self.client.get(self.cx.reader(), path)
    }

    fn items(&self, query: &str) -> anyhow::Result<Vec<Value>> {
        let page = self.get(&format!("{OWN}/items?{query}"))?.expect(200)?;
        page.json()?.at("items").as_array().cloned().context("no items")
    }

    fn part(&self, path: &str, range: &str) -> anyhow::Result<Reply> {
        self.client
            .send(Method::GET, self.cx.reader(), path, None, &[("Range", range)])
    }
}

fn length(reply: &Reply) -> usize {
    reply.raw.map_or(0, |(length, _)| length)
}

fn own_files(cx: &Context<'_>) -> anyhow::Result<()> {
    let listener = Listener::new(cx)?;
    let folder = listener.with_files()?;
    let shown = listener.client.get(As::Cookie(&listener.owner), FOLDERS)?.expect(200)?;
    let shown = shown.json()?.at("folders").at(0).clone();
    ensure!(shown.at("unreadable") == 2, "{shown}");
    listed(&listener)?;
    streamed(&listener).and_then(|()| television(&listener))?;
    listener.may(FILES, &[])?;
    refused(
        &listener.get(&format!("{OWN}/items?view=tracks"))?,
        404,
        "music_source_not_found",
    )?;
    listener.removes(&folder)
}

fn listed(listener: &Listener<'_>) -> anyhow::Result<()> {
    let sources = listener.get(MINE)?.expect(200)?;
    let can = sources.json()?.at("sources").at(0).at("can").clone();
    ensure!(
        can.at("streams") == true && can.at("artwork") == true && can.at("metadata") == true,
        "{can}"
    );
    ensure!(
        can.at("controls") == false && can.at("destinations") == false && *can.at("actions") == json!([]),
        "{can}"
    );
    ensure!(
        listener.items("view=tracks")?.len() == TONES,
        "not every tone is listed"
    );
    let albums = listener.items("view=albums")?;
    let mut lengths: Vec<u64> = albums
        .iter()
        .filter_map(|album| album.at("details").at("seconds").as_u64())
        .collect();
    lengths.sort_unstable();
    ensure!(lengths == [2, 10], "{albums:?}");
    let evening = listener.items("view=playlists")?;
    let inside = text(evening.first().context("no playlist")?, "id")?;
    let inside = listener.items(&format!("view=inside&inside={inside}"))?;
    ensure!(inside.len() == 2, "a playlist reached outside its folder: {inside:?}");
    let found = listener.items("view=search&q=TIDE")?;
    let first = found.first().context("nothing found")?;
    ensure!(first.at("details").at("artist") == "The Tones", "{first}");
    ensure!(
        first.at("details").at("seconds") == 2 && first.at("details").at("year") == 2024,
        "{first}"
    );
    let tagged = albums.iter().find(|album| album.at("details").at("seconds") == 10);
    let album = text(tagged.context("no album")?, "id")?;
    let cover = listener
        .get(&format!("{OWN}/items/{album}/artwork?size=64"))?
        .expect(200)?;
    let kind = cover.header_values("content-type");
    ensure!(
        kind.iter().all(|kind| kind.starts_with("image/")) && length(&cover) > 0,
        "{kind:?}"
    );
    for query in ["view=tracks&limit=0", "view=songs", "view=search"] {
        refused(
            &listener.get(&format!("{OWN}/items?{query}"))?,
            422,
            "invalid_music_request",
        )?;
    }
    Ok(())
}

fn streamed(listener: &Listener<'_>) -> anyhow::Result<()> {
    let mut kinds = Vec::new();
    for track in listener.items("view=tracks")? {
        let path = format!("{OWN}/items/{}/audio", text(&track, "id")?);
        let whole = listener.get(&path)?.expect(200)?;
        let size = length(&whole);
        kinds.extend(whole.header_values("content-type").into_iter().map(str::to_owned));
        ensure!(size > 1000, "{track}: {size} bytes");
        let start = listener.part(&path, "bytes=0-99")?.expect(206)?;
        let end = listener.part(&path, "bytes=-100")?.expect(206)?;
        ensure!((length(&start), length(&end)) == (100, 100), "the wrong part was sent");
        let last = format!("bytes {}-{}/{size}", size - 100, size - 1);
        ensure!(
            end.header_values("content-range") == [last.as_str()],
            "{:?}",
            end.headers
        );
        let beyond = listener.part(&path, &format!("bytes={size}-"))?.expect(416)?;
        ensure!(
            beyond.header_values("content-range") == [format!("bytes */{size}")],
            "{:?}",
            beyond.headers
        );
    }
    kinds.sort_unstable();
    let expected = [
        "audio/flac",
        "audio/mp4",
        "audio/mpeg",
        "audio/ogg",
        "audio/ogg; codecs=opus",
        "audio/wav",
    ];
    ensure!(kinds == expected, "{kinds:?}");
    for id in [
        "..%2F..%2Fkey",
        "t-..%2FPrivate%2Fsecret.wav",
        "%2Fetc%2Fpasswd",
        "t-none",
    ] {
        let crafted = listener.get(&format!("{OWN}/items/{id}/audio"))?;
        refused(&crafted, 404, "music_not_found")?;
    }
    Ok(())
}

fn television(listener: &Listener<'_>) -> anyhow::Result<()> {
    let tv = tv(&quietly(listener.cx, &listener.client))?;
    let tv = As::Cookie(&tv);
    let shown = listener.client.get(tv, MINE_ON_TV)?.expect(200)?;
    ensure!(
        *shown.json()? == *listener.get(MINE)?.expect(200)?.json()?,
        "a TV is offered other music than its reader: {}",
        shown.json()?
    );
    let own = format!("{MINE_ON_TV}/{FILES}");
    let tracks = listener
        .client
        .get(tv, &format!("{own}/items?view=tracks"))?
        .expect(200)?;
    let id = text(tracks.json()?.at("items").at(0), "id")?;
    let audio = format!("{own}/items/{id}/audio");
    let part = [("Range", "bytes=0-99")];
    let heard = listener
        .client
        .send(Method::GET, tv, &audio, None, &part)?
        .expect(206)?;
    ensure!(length(&heard) == 100, "the wrong part was sent to a TV");
    let albums = listener
        .client
        .get(tv, &format!("{own}/items?view=albums"))?
        .expect(200)?;
    let album = text(albums.json()?.at("items").at(0), "id")?;
    let cover = listener
        .client
        .get(tv, &format!("{own}/items/{album}/artwork?size=64"))?;
    ensure!([200, 204].contains(&cover.status), "a cover on a TV: {}", cover.status);
    for who in [As::Nobody, listener.cx.reader()] {
        ensure!(
            listener.client.get(who, MINE_ON_TV)?.status == 401,
            "a TV's music was listed without a paired TV"
        );
    }
    ensure!(
        listener.client.get(tv, ADMIN)?.status == 403,
        "a TV may look after the music"
    );
    Ok(())
}

fn chosen(cx: &Context<'_>) -> anyhow::Result<()> {
    let listener = Listener::new(cx)?;
    let folder = listener.with_files()?;
    let (edition, href) = cx.chapter()?;
    let path = format!("/api/v2/me/books/{}/music", cx.book);
    let shown = format!("{path}?edition={edition}");
    let put = |body: &Value| listener.client.put(cx.reader(), &path, body);
    let nothing = listener.get(&shown)?.expect(200)?;
    ensure!(
        *nothing.json()? == json!({"on": false, "chapters": []}),
        "{}",
        nothing.json()?
    );
    let evening = listener.items("view=playlists")?;
    let item = text(evening.first().context("no playlist")?, "id")?;
    let pick = json!({"on": true, "set": "music", "source": FILES, "item": item, "edition": edition});
    put(&pick)?.expect(200)?;
    let quiet = json!({"set": "none", "edition": edition, "chapters": [href]});
    let kept = put(&quiet)?.expect(200)?;
    let kept = kept.json()?;
    ensure!(
        kept.at("book").at("title") == "Evening" && kept.at("chapters").at(0).at("music").at("kind") == "none",
        "{kept}"
    );
    refused(
        &put(&json!({"set": "none", "edition": edition, "chapters": ["nowhere"]}))?,
        422,
        "invalid_music_choice",
    )?;
    let here = json!({"edition": edition, "from": href, "to": href});
    let followed = listener.client.post(cx.reader(), &format!("{path}/chapter"), &here)?;
    ensure!(
        followed.expect(200)?.json()?.at("changed") == false,
        "the same chapter changed the music"
    );
    listener.removes(&folder)?;
    let kept = listener.get(&shown)?.expect(200)?;
    let kept = kept.json()?;
    ensure!(
        kept.at("book").at("title") == "Evening" && kept.at("book").at("available") == false,
        "a choice was lost with its music: {kept}"
    );
    put(&json!({"on": false, "set": "nothing"}))?.expect(200)?;
    let back = put(&json!({"set": "nothing", "edition": edition, "chapters": [href]}))?.expect(200)?;
    ensure!(
        *back.json()? == json!({"on": false, "chapters": []}),
        "{}",
        back.json()?
    );
    Ok(())
}

fn elsewhere(cx: &Context<'_>) -> anyhow::Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()?;
    let service = runtime.block_on(MusicService::start())?;
    let listener = Listener::new(cx)?;
    let settings = json!({"values": {"service.address": service.address(), "service.key": KEY}});
    let quiet = quietly(cx, &listener.client);
    install(&quiet, "hello-remote", "hello-remote", &["network:service"])?;
    listener
        .client
        .put(
            As::Cookie(&listener.owner),
            "/api/v2/admin/plugins/hello-remote/settings",
            &settings,
        )?
        .expect(200)?;
    let done = speakers(&listener, &service);
    remove(&quiet, "hello-remote")?;
    done
}

fn speakers(listener: &Listener<'_>, service: &MusicService) -> anyhow::Result<()> {
    let (player, places) = (format!("{REMOTE}/player"), format!("{REMOTE}/destinations"));
    refused(&listener.get(&player)?, 404, "music_source_not_found")?;
    listener.may("hello-remote", &[&listener.me])?;
    let reader = listener.cx.reader();
    let tell = |body: &Value| listener.client.post(reader, &player, body);
    let play = json!({"action": "play", "item": QUIET});
    refused(&tell(&play)?, 409, "music_destination_needed")?;
    let choose = |id: &str| listener.client.put(reader, &places, &json!({"destination": id}));
    choose("study")?.expect(200)?;
    ensure!(!service.plays_at("study"), "choosing a speaker started the music");
    tell(&play)?.expect(200)?;
    ensure!(
        service.plays_at("study") && !service.plays_at("kitchen"),
        "it plays somewhere else"
    );
    service.loses("study");
    refused(&listener.get(&player)?, 409, "music_destination_gone")?;
    let left = listener.get(&places)?.expect(200)?;
    ensure!(left.json()?.at("lost") == "Study", "{}", left.json()?);
    ensure!(!service.plays_at("kitchen"), "the music moved by itself");
    choose("kitchen")?.expect(200)?;
    ensure!(!service.plays_at("kitchen"), "choosing a speaker started the music");
    tell(&play)?.expect(200)?;
    listener.may("hello-remote", &[])?;
    ensure!(
        !service.plays_at("kitchen"),
        "music went on after the owner took access away"
    );
    refused(&tell(&play)?, 404, "music_source_not_found")
}
