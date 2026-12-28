# Films, series and trailers

**Approved on December 25, 2026.** [Stage 1](#stage-1-as-built) is built: a book's trailer on the TV's Home. So is
[stage 2](#stage-2-as-built): watching films and series from folders. The rest is a plan. It covers a plugin contract for
video, links from books to their films, trailers on Home, and playing. Outside facts were looked up on December 25, 2026
([sources](#sources-and-what-is-unproven)). Names and numbers are drafts.

Video comes from plugins, like music. **Video files**, the official example, plays films from folders the owner chose.
A plugin for **Plex** or Jellyfin brings a whole media server. Both end up in the same Library, Home, Search and player.
Which book became which film, what each person watched and who may watch stay in the server, whatever plugin is there.

Decided with the approval:

1. No trailer plays by itself for a book the reader is in the middle of.
2. A service's own player page opens only in a browser, never inside our apps.
3. Converting films a device can't play comes later. Until then a media server such as Plex converts its own films.

## Four ways to play

| | FILE | STREAM | EMBED | CONTROLS |
| --- | --- | --- | --- | --- |
| The plugin names | A file in a chosen folder | A stream on the owner's media server or a declared host | A service's own player page | An item on another app or device |
| Who sends the picture | WordPerch, straight from disk | WordPerch, passing it on | The service, to the browser | The other device |
| Buttons | Ours | Ours | The service's own | Ours, for declared commands |
| Trailer on Home | Yes | From the owner's media server only | Never | Never |
| Example | Video files | Plex, Jellyfin | A YouTube-style plugin, unsupported | A TV box |

An item says which ways it has, so the app has no code for a particular service. Film bytes never pass through a
plugin's sandbox.

## The contract

Contract `video`, version 1, in plugin API 2.10. New crates `video-api` and `video` follow the [Rust
architecture](../../contributing/rust-architecture.md). The [rules for
growing](background-music.md#adding-a-capability-later) are the same as for music: an interface never changes once
shipped, undeclared means absent, declared means exported.

| Name in the manifest | Interface | Without it |
| --- | --- | --- |
| Required | `video` | |
| `FILE`, `STREAM`, `EMBED`, `CONTROLS` | `video-file`, `video-stream`, `video-embed`, `video-control` | At least one is needed |
| `CHANGES` | `video-changes` | The whole list is compared each time |
| `DETAILS`, `ARTWORK` | `video-details`, `video-artwork` | Title and year, and a drawn poster |
| `MEDIA` | `video-media` | Quality is unknown until it plays |
| `SUBTITLES`, `CHAPTERS` | `video-subtitles`, `video-chapters` | Only what is inside the file |
| `COLLECTIONS` | `video-collections` | No collections |
| `VISIBLE` | `video-visible` | The admin's choice alone decides who sees what |
| `WATCHED` | `video-watched` | Watching stays in WordPerch |

The interfaces stay in a draft package that only our own plugins can use until Video files **and** Plex work with
them. Then they move into the plugin API and freeze.

```wit
interface video-types {
    use fact-types.{identifier};

    enum kind { film, series, season, episode, collection, clip }
    enum clip-kind { trailer, teaser, featurette, interview, behind-the-scenes, deleted-scene, other }

    /// One copy of an item, such as its 4K file. `way` is a name from the manifest. A server ignores one it doesn't know.
    record version { id: string, name: option<string>, way: string }

    record item {
        /// The plugin's own, at most 500 characters. It stays the same when the file moves or is replaced.
        id: string,
        /// Changes when anything else about the item does.
        revision: string,
        kind: kind,
        title: string,
        sort-title: option<string>,
        /// The series of a season, the season of an episode, whatever a clip belongs to.
        parent: option<string>,
        /// The season's or episode's number. 0 is for specials.
        number: option<u32>,
        /// The last number, for a file that holds several episodes.
        number-end: option<u32>,
        clip: option<clip-kind>,
        year: option<u16>,
        added-at: option<s64>,
        /// A folder or library the admin can allow or refuse for each reader.
        section: option<string>,
        /// Such as `imdb`, `tmdb`, `tvdb`, `wikidata`.
        identifiers: list<identifier>,
        /// In whole years. None when it isn't known, which is never the same as 0.
        minimum-age: option<u8>,
        /// Empty for a series, season or collection.
        versions: list<version>,
    }

    record section { id: string, name: string }
    record file-place { folder: string, path: string, stamp: string }

    /// Where the server fetches something.
    variant place {
        file(file-place),
        /// Relative to the owner's address, as in `service`. The host adds the reader's sign-in.
        service(string),
        /// https, on a host in the manifest's `video.hosts`. No sign-in is ever added.
        public(string),
    }

    enum track-kind { audio, subtitle }
    record track {
        id: string, kind: track-kind, codec: string, language: option<string>, name: option<string>,
        channels: option<u8>, forced: bool, usual: bool, hearing-impaired: bool,
    }

    enum play-state { playing, paused, buffering, ended, stopped }

    variant video-failure {
        not-signed-in,
        not-found,
        /// This reader's own account may not see it.
        not-allowed,
        /// The reason, for the owner's log.
        cannot-play(string),
        busy(option<u32>),
        unreachable,
        failed(string),
    }
}

interface video {
    use video-types.{item, section, video-failure};

    record listed { id: string, revision: string }
    record listing { rows: list<listed>, after: option<string> }

    sections: func() -> result<list<section>, video-failure>;
    /// Everything the source has, in any steady order, at most 1,000 a page. Clips are listed too. With `accounts`,
    /// the host calls this with the sign-in of the admin who added the source.
    catalogue: func(after: option<string>) -> result<listing, video-failure>;
    /// At most 100 at once, asked only for a new id or revision. One that is gone is left out.
    items: func(ids: list<string>) -> result<list<item>, video-failure>;
}

interface video-file {
    use video-types.{file-place, video-failure};
    /// Called while indexing, so playing a file tells the plugin nothing.
    file: func(item: string, version: string) -> result<file-place, video-failure>;
}

interface video-stream {
    use types.{pairs};
    use video-types.{place, track, play-state, video-failure};

    record picture-ability { codec: string, profiles: list<string>, max-level: option<u32>, max-width: u32, max-height: u32, bits: u8, ranges: list<string> }
    record sound-ability { codec: string, max-channels: u8 }
    /// What this device plays. `ranges` and `containers` hold names such as `hdr10`, `dolby-vision-8`, `mp4`, `mkv`.
    record device {
        containers: list<string>, pictures: list<picture-ability>, sounds: list<sound-ability>,
        subtitles: list<string>, hls: bool, max-bits-per-second: option<u64>, away-from-home: bool,
    }

    enum purpose { watch, preview }
    record wish {
        item: string, version: string, start-ms: u64, audio: option<string>, subtitle: option<string>,
        device: device, purpose: purpose,
        /// False when the reader doesn't want the service to remember where they are.
        remember: bool,
    }

    enum shape { whole-file, hls }
    enum effort { as-is, repacked, converted }
    record opened {
        /// The plugin's own name for this session.
        session: string,
        place: place,
        /// Extra headers for a `service` place, such as this device's profile. The host refuses `Host`, `Range`, `Cookie`
        /// and any header a sign-in uses.
        headers: pairs,
        shape: shape,
        /// How hard the service has to work. A preview is refused unless this is `as-is`.
        effort: effort,
        /// The place in the film where the stream's own zero is.
        zero-ms: u64,
        duration-ms: option<u64>,
        /// False: a jump, or another audio or subtitle track, needs a new `open`.
        jumps: bool,
        tracks: list<track>,
        /// Seconds between reports, from 5 to 60.
        report-every: u32,
    }

    open: func(wish: wish) -> result<opened, video-failure>;
    /// On every change of state and every `report-every` seconds. This also keeps the session alive.
    report: func(item: string, session: string, state: play-state, at-ms: u64) -> result<_, video-failure>;
    /// Called once for each session that `open` returned, also when the device vanished or the server restarted.
    close: func(item: string, session: string, at-ms: u64) -> result<_, video-failure>;
}

interface video-embed {
    use video-types.{play-state, video-failure};

    /// How to talk to the page, as data. Without it the page keeps its own buttons and WordPerch keeps no place.
    record messages {
        /// The only origin messages go to and come from. It must be one of `video.hosts`.
        origin: string,
        hello: option<string>,
        play: string,
        pause: string,
        /// `{seconds}` is filled in.
        seek: option<string>,
        /// JSON pointers into the page's messages.
        state-at: string,
        states: list<tuple<string, play-state>>,
        seconds-at: option<string>,
        length-at: option<string>,
    }
    /// `address` is https, on one of `video.hosts`.
    record player-page { address: string, messages: option<messages>, wide: u32, high: u32 }
    page: func(item: string, version: string, start-seconds: u32) -> result<player-page, video-failure>;
}

interface video-control {
    use video-types.{play-state, video-failure};
    record screen { id: string, name: string }
    record now { item: option<string>, state: play-state, at-ms: option<u64>, duration-ms: option<u64> }
    /// Each needs its name in the manifest: PLAY, PAUSE, SEEK, STOP.
    variant command { play(tuple<string, u64>), resume, pause, seek(u64), stop }
    screens: func() -> result<list<screen>, video-failure>;
    /// Only ever on the screen that is named.
    control: func(screen: string, command: command) -> result<_, video-failure>;
    playing: func(screen: string) -> result<now, video-failure>;
}

interface video-changes {
    use video.{listed};
    use video-types.{video-failure};
    /// With `start-over` the server reads the whole catalogue again.
    record changes { changed: list<listed>, removed: list<string>, cursor: string, more: bool, start-over: bool }
    since: func(cursor: option<string>) -> result<changes, video-failure>;
}

interface video-details {
    use video-types.{video-failure};
    record credit { name: string, job: string, character: option<string> }
    record description {
        id: string, summary: option<string>, genres: list<string>, credits: list<credit>, certificate: option<string>,
        first-shown: option<string>, duration-ms: option<u64>, studio: option<string>,
    }
    details: func(ids: list<string>) -> result<list<description>, video-failure>;
}

interface video-artwork {
    use video-types.{video-failure};
    enum picture { poster, backdrop, logo, still }
    /// JPEG, PNG or WebP, at most 4 MiB.
    artwork: func(item: string, picture: picture, width: u32) -> result<option<list<u8>>, video-failure>;
}

interface video-media {
    use video-types.{track, video-failure};
    record contents { container: string, codec: string, width: u32, height: u32, bits: u8, range: option<string>, bits-per-second: option<u64>, duration-ms: u64, tracks: list<track> }
    /// For streams. The server reads files itself.
    media: func(item: string, version: string) -> result<contents, video-failure>;
}

interface video-subtitles {
    use video-types.{place, track, video-failure};
    record beside { track: track, place: place }
    subtitles: func(item: string, version: string) -> result<list<beside>, video-failure>;
}

interface video-chapters {
    use video-types.{video-failure};
    enum mark-kind { chapter, recap, intro, credits }
    record mark { kind: mark-kind, title: option<string>, start-ms: u64, end-ms: option<u64> }
    chapters: func(item: string, version: string) -> result<list<mark>, video-failure>;
}

interface video-collections {
    use video-types.{video-failure};
    members: func(collection: string) -> result<list<string>, video-failure>;
}

interface video-visible {
    use video-types.{video-failure};
    record seen { ids: list<string>, after: option<string> }
    /// Every id this reader's own account can see, at most 5,000 a page.
    visible: func(after: option<string>) -> result<seen, video-failure>;
}

interface video-watched {
    use video-types.{video-failure};
    record watched { item: string, at-ms: u64, finished: bool, changed-at: s64 }
    record watched-page { rows: list<watched>, cursor: string, more: bool }
    since: func(cursor: option<string>) -> result<watched-page, video-failure>;
    write: func(rows: list<watched>) -> result<_, video-failure>;
}
```

### One plugin, several kinds, one sign-in

A Plex server also has music. Today a music plugin may provide nothing else, because it must never learn what is read.
That becomes: a **media plugin** provides any of `video`, `background-music` and later audiobooks, and nothing outside
that group. It still can't ask for books, text or reading events. All its contracts share one address and one sign-in.

Signing in is an interface of its own, so other plugins can use it. The host keeps every token in the
[credential vault](credential-vault.md). The plugin only sees handles such as `secret:3`, which the host fills in.

```wit
interface account-service {
    use types.{pairs};
    /// `host` is one of `accounts.hosts`, or `service` for the owner's address.
    record account-request { host: string, method: string, path: string, headers: pairs, body: option<tuple<string, list<u8>>> }
    /// Fields named in `accounts.secrets` arrive as handles. At most 8 MiB.
    record account-reply { status: u16, body: list<u8> }
    send: func(request: account-request) -> result<account-reply, string>;
    /// Keeps what a handle stands for under a name from the manifest, for this reader.
    keep: func(name: string, handle: string) -> result<_, string>;
    /// A random name for this WordPerch and this plugin. It says nothing about either.
    installation: func() -> string;
    /// This reader's Ed25519 key for this plugin, as a JWK. The private half never leaves the host.
    public-key: func() -> string;
    /// A signed JWT with this header and these claims.
    sign: func(header: string, claims: string) -> result<string, string>;
}

interface accounts {
    use types.{pairs};
    /// A code to confirm somewhere else. `page` must be on one of `accounts.pages`.
    record code { code: string, page: option<string>, seconds-left: u32, ask-every: u32 }
    record profile { id: string, name: string }
    record field { name: string, label: string, secret: bool }
    record account { id: string, name: string, renew-in: option<u32> }
    variant stage { show(code), choose(list<profile>), fill(list<field>), done(account), refused(string) }
    /// The value of a secret field is a handle.
    variant answer { start, ask-again, chosen(string), filled(pairs) }
    /// The host keeps `note` between steps and gives it back.
    record turn { stage: stage, note: string }
    step: func(answer: answer, note: string) -> result<turn, string>;
    renew: func() -> result<account, string>;
    leave: func() -> result<_, string>;
}

world video-plugin { import service; export video; }
world accounts-plugin { import account-service; export accounts; }
```

Every optional interface gets its own pair of worlds, as in [`plugin.wit`](../../../plugins/wit/plugin.wit).

### Manifest

```json
{
  "id": "plex", "name": "Plex", "version": "1.0.0", "api": 2, "apiMinor": 10,
  "permissions": ["storage"],
  "provides": [{ "contract": "video", "version": 1 }, { "contract": "background-music", "version": 1 }],
  "service": { "label": "Your Plex server", "help": "Its address at home", "key": "NONE", "paths": ["library/", "video/", "photo/", ":/"] },
  "accounts": {
    "who": "EACH_READER",
    "hosts": ["plex.tv", "clients.plex.tv"], "pages": ["app.plex.tv"],
    "headers": { "Accept": "application/json", "X-Plex-Product": "WordPerch", "X-Plex-Client-Identifier": "{installation}" },
    "secrets": [
      { "name": "account", "fields": ["authToken", "auth_token"], "header": "X-Plex-Token", "value": "{secret}", "for": ["plex.tv", "clients.plex.tv"] },
      { "name": "server", "fields": ["accessToken"], "header": "X-Plex-Token", "value": "{secret}", "for": ["service"] }
    ]
  },
  "video": { "ways": ["STREAM"], "has": ["DETAILS", "ARTWORK", "MEDIA", "CHAPTERS", "COLLECTIONS", "VISIBLE", "WATCHED"], "hosts": [] },
  "music": { "plays": ["STREAMS"], "lists": ["ALBUMS", "PLAYLISTS", "TRACKS"] },
  "data": { "sends": "What you play and where you stopped", "to": "Your Plex server. Signing in also uses plex.tv", "kept": "Nothing", "paidBy": "READER", "signIn": "EACH_READER" }
}
```

`accounts`, `video` and the value `EACH_READER` are new, and `service.paths` must start to allow `:`, which Plex's paths
use. Video files has `folders:read`, a `folders` section, `ways: ["FILE"]` and no `service` or `accounts`.

## The library

The server keeps **its own index** of every source, the way it mirrors [Kavita](library-provider.md). Lists, Home and
Search never wait for a plugin. The [budgets for large libraries](large-libraries.md) apply, tested with 100,000 items.

- **Changes.** As soon as a plugin has written down what changed in its folders, when an admin asks, and otherwise every
  15 minutes, the server reads the changes or compares revisions, then fetches only what differs. An item counts as gone
  only after a complete list without it.
- **A failed or late answer.** The server asks that plugin again after 10 seconds, then after 1 and 5 minutes, then as
  usual. A service that names a longer wait gets it. Each plugin is looked at on its own, so one that hangs holds up no
  other (`crates/http/src/api/screen/rounds.rs`).
- **Source off or unreachable.** Its items stay, marked "Your Plex server isn't answering". Another copy plays if there
  is one.
- **One film, many copies.** The server's own record of a film, series, season or episode is a **screen work**. Copies
  that share a standard identifier join it by themselves, unless title and year both disagree. A matching title and year
  is only a suggestion to the admin. Joining can be undone.
- **Which copy plays.** The reader's choice for this film; then copies this device plays as they are, best picture
  first; then repacked; then converted. On a tie, a file wins, then the admin's order of sources. A new source starts
  last.

### A book and its film

A link joins a book or book series to a screen work. The kinds are *adaptation*, *loosely based*, *novelisation* and
*about*. A book can have many films and a film many books. The link holds the work's identifiers, title, year, who said
it and who confirmed it. It exists with no video at all, and the book's page then simply names the film.

1. **The admin's own choice** always wins, including "these don't belong together".
2. **Files** give the film's identifiers through folder names and `.nfo`. An equal title only makes a suggestion.
3. **A facts source** may say it, under the [outside sources](outside-sources.md) rules, once an admin turned it on.
   Wikidata has "based on" (P144), under CC0. A link is confirmed by itself only if identifiers match on both sides.
   TMDB isn't suitable: its terms rule out use with AI.
4. **AI** may propose an identifier and nothing more. It is looked up in a source and an admin confirms it.

A video plugin is never told about links. A facts source answers through an optional interface of its own:

```wit
interface facts-screen {
    use fact-types.{identifier, ask, reply};
    enum relation { adaptation, loosely-based, novelisation, about }
    enum screen-kind { film, series }
    record screen-fact {
        kind: screen-kind, relation: relation, title: string, year: option<u16>, link: option<string>,
        /// Those of the film or series.
        identifiers: list<identifier>,
        /// Those the source gives for the book. The server compares them with its own.
        book: list<identifier>,
    }
    variant screen-step { ask(ask), found(list<screen-fact>), nothing, busy(option<u32>), failed(string) }
    begin: func(book: list<identifier>) -> screen-step;
    next: func(book: list<identifier>, note: string, reply: reply) -> screen-step;
}
```

### Finding the right place again

Nothing stores a path or address. A copy is *source plugin + item id*, and it is resolved at each play.

| What happens | Result |
| --- | --- |
| The file moves | The same item: the `stamp` has a part that survives a move |
| The file is replaced | The same item and place, with a new revision. A place past the new end starts over |
| Moved and replaced | A new item. It joins the same work by identifier, otherwise it is suggested |
| Folder or disk missing | Marked unavailable. Nothing is forgotten |
| Plugin removed | Copies go. Works, links and places stay, and are found again when it returns |
| Second source | Another copy of the same work, with the same place |

### Server tables

This is the whole plan. Stage 1 made the tables for links, trailers and access, and stage 2 those for shelves and
places. Numbers stay open until the join. `crates/video` owns all of them.

```sql
screen_works(id, kind, parent, number, title, sort_title, year, minimum_age, added_at)
screen_identifiers(work, kind, value)
screen_links(id, book_work, book_series, work, kind, said_by, state, decided_by, decided_at)  -- one of the two book columns; state SUGGESTED | CONFIRMED | REFUSED
video_items(source, item, revision, kind, parent, number, title, year, section, minimum_age, clip_kind, seen_in_sync, gone_at)
video_item_identifiers(source, item, kind, value)
video_versions(source, item, version, way, place, media)   -- place: only a FILE's folder id, path and stamp, refreshed by each sync
screen_copies(work, source, item, joined_by)
video_access(reader, source, section)
video_visible(reader, source, item)
watch_places(reader, work, at_ms, duration_ms, finished_at, changed_at, said_by, off_tv)
watch_history(reader, work, started_at, ended_at)
watch_sent(reader, source, item, at_ms, finished, changed_at)
video_search                                               -- FTS5: titles, people, year
```

`video_versions.place` is a cache for resolving, not a reference: links and places never point to it.

### API

Each reader route has a `/api/v2/display/…` twin for a paired TV. Admin routes need `ManageLibraries`.

| Route | Does |
| --- | --- |
| `GET /api/v2/me/video?kind=&query=&order=&after=&limit=` | A page of films, series or both. With `query`, only those whose title has a word that starts with each word asked for, accents or not |
| `GET /api/v2/me/video/works/{work}`, `…/artwork/{picture}` | One work: details, seasons, clips, copies, books |
| `GET /api/v2/me/video/continue` | Continue Watching |
| `GET /api/v2/me/books/{book}/screen` | The films of a book, and its trailer |
| `POST /api/v2/me/video/works/{work}/play` | Starts playing: sends what the device can play, gets the answer below |
| `POST /api/v2/me/video/plays/{play}/report`, `DELETE …/{play}` | State and place, and the end |
| `GET /api/v2/play/{part}?ticket=…` | The bytes, with ranges |
| `PUT /api/v2/me/video/works/{work}/watched` | Watched or not watched |
| `PUT /api/v2/me/video/works/{work}/off-tv` | Keeps it off every TV. Only from the reader's own devices |
| `GET, DELETE /api/v2/me/video/history` | What this reader watched. Only on their own devices |
| `GET, POST, DELETE /api/v2/me/plugins/{plugin}/account` | The sign-in steps |
| `GET, POST, PUT /api/v2/admin/screen/links` | Links and suggestions |
| `GET /api/v2/admin/video`, `PUT …/sources/{source}/readers` | Who may watch, for a whole plugin or one of its folders |

```json
{
  "play": "p_7c…", "way": "STREAM", "source": { "id": "plex", "name": "Plex" }, "effort": "AS_IS",
  "media": { "address": "api/v2/play/main.m3u8?ticket=t_9f…", "shape": "HLS", "zeroMs": 0, "jumps": true },
  "startMs": 1830000, "durationMs": 7260000, "reportEverySeconds": 10,
  "audio": [{ "id": "a1", "language": "en", "name": "English 5.1", "chosen": true }],
  "subtitles": [{ "id": "s2", "language": "en", "address": "api/v2/play/s2.vtt?ticket=t_9f…" }],
  "chapters": [{ "kind": "INTRO", "startMs": 61000, "endMs": 120000 }]
}
```

New failure codes: `video_source_off`, `video_unreachable`, `video_not_signed_in`, `video_not_allowed`,
`video_cannot_play`, `video_too_many_playing`.

## Playing

### What devices can really play

| | iPhone, iPad | Android phone, Android TV | Browser |
| --- | --- | --- | --- |
| Player | AVPlayer | Media3 | `<video>` |
| Files | MP4, MOV, HLS. No MKV | MP4, MKV, WebM, TS, HLS | MP4, WebM. HLS in Safari, elsewhere mostly by script |
| Picture | H.264, HEVC. AV1 on newer models | Whatever the chip decodes | H.264. HEVC and AV1 depend on the machine |
| Sound | AAC, FLAC, Dolby. No DTS | Depends on the device and receiver | AAC, Opus. Dolby rarely, no DTS |
| HDR | HDR10, HLG, Dolby Vision | Depends on the TV | Not promised |
| Picture subtitles (PGS, VobSub) | No | Yes | No |

The app asks the device and never guesses from the model. The sandboxed content helper reads what is in a file, and the
server compares. If a film can't play, WordPerch says why in one sentence.

1. **As it is.** The first stages do only this.
2. **Repacked** into HLS, without touching picture or sound. Cheap. It opens most MKV files to the iPhone.
3. **Converted.** One 4K film can fill a home server without a hardware encoder. Burning in picture subtitles always
   converts. HDR must be mapped to plain colour or it looks washed out. Dolby Vision may have to fall back to HDR10.
   Surround becomes stereo where needed.

A media server does steps 2 and 3 for its own films. For files, ffmpeg would do them in the content helper's sandbox. It
is LGPL, but parts such as x264 make a build GPL. Its project gives no assurance about patents, and H.264, HEVC and
Dolby have patent holders. So converting comes last and is off until an admin adds it.

### Relaying

- **The server relays every STREAM.** The media server sees WordPerch, never the device. A device gets a WordPerch
  address with a random ticket, tied to one reader, device and item. Tickets aren't logged. They end with the session,
  after two minutes without a report or request, and when access is withdrawn. A paused film reports, so it stays.
- **HLS playlists are rewritten line by line.** Every address in them, keys and subtitles included, becomes a part of
  the ticket. One that leaves the plugin's place is refused. An unknown tag with an address is dropped.
- **Fetching directly** is allowed only from a `public` place, with the admin's yes for that source, because that
  service then sees each device's address. Never with a sign-in, and never for a trailer on Home.
- **Sessions.** Device abilities go to `open`. A new `open` follows a jump or another track when `jumps` is false. If
  the device vanishes the server calls `close`; after a restart it closes the sessions it had written down.

### One player for everything

The pause view being built for books (title, timeline, round buttons, Info, chapters, Continue) takes a small
description: what it is called, a timeline in words or seconds, marks, and up to three buttons. Focus, Listen,
audiobooks and video each provide one. The controls are Flutter. Only the picture is the platform's, on Android in a
`SurfaceView`, which HDR and true 4K need.

The phone remote and "With your TV" get film commands: play, pause, jump, subtitles, audio, next episode. Leaving the
app on a TV pauses. One thing sounds at a time: a film pauses music and stops reading aloud.

### The trailer on Home

The still picture comes first. After the light rests on the card for 2.5 seconds, the trailer fades in, muted, under the
title. It stops as soon as the light moves, and plays once. OK opens the book, as today. There, *Trailer* plays it large
with sound, and *Watch the film* starts the film if there is one. It never starts while a book is read aloud, music
plays or a call runs, with reduced motion, on a metered connection, or if it can't play as it is. Then the card is
simply today's card. A media server does learn that a trailer was opened, though not for which book.

**Trailers spoil books.** By default none plays by itself for a book the reader is in the middle of. Nor does one play
by itself on a TV if the film is for adults or above the reader's age limit. One switch: *Trailers on Home*.

EMBED can't do any of this: YouTube allows nothing drawn over its player.

## Watching and people

Without a video source, none of this shows. Continue Watching is a row of its own on Home, below the reading rows.
Watching never changes a reading place, and reading never changes a watching place. A work counts as watched when the
credits begin, or at 95 percent. Stage 2 knows only the 95 percent.

- **Who may watch.** Nobody but the admin until the admin says so, per source and section, as with music. A film shows
  only to someone who may see one of its copies, with details from those copies only. A linked film without a copy shows
  its title and year, within the reader's age limit.
- **Own accounts.** On a media server, each reader connects their own account or profile on their phone. What it may see
  is what they see here, narrowed further by WordPerch, never widened. A reader without one sees nothing of that source.
  An admin can connect a child to a managed profile.
- **Children.** A reader can have a highest age. An unknown age counts as too high. If copies disagree, the higher age
  wins. Kavita's "include unknowns" is about books and doesn't open a film. A film whose age is lost while it plays
  stops, and nothing names it any more: no shelf, place, picture, trailer or line on a book's page.
- **In step.** Connecting asks once: "Keep your place in step with Plex?" If yes, places go both ways. The newest change
  wins, except that an older place never undoes "watched". WordPerch recognises its own changes coming back. If no,
  WordPerch reads and writes no places there, as far as the service lets a film play without keeping one.
- **Private.** *Keep off the TV* hides a title from every shared screen. History is shown only on the reader's own
  devices.
- **Settings.** Trailers on Home, subtitle language, audio language. Everything works from the phone.

## Three plugins on paper

**Video files.** It walks the chosen folders for video endings. `Title (Year) [imdbid-…]` names a film, `S01E02` an
episode, and `trailer.mp4`, `…-trailer.mp4` and `trailers/` its trailers. Artwork, `.nfo` and `.srt` files lie beside
them. It keeps ids in `records`, found first by stamp, then by path. *The contract had to change:* `file` is asked while
indexing, so the plugin doesn't learn what is played.

**Plex.** The admin enters the address and signs in; each reader then does the same. `accounts.step` asks plex.tv for a
code, the reader confirms on Plex's own page, and `keep` stores two tokens: the account's, and the one for this server.
`catalogue` pages through the libraries. `open` turns `device` into Plex's decision request, then names its HLS stream
or file. `report` sends Plex's timeline every 10 seconds, and `close` sends "stopped". *Changes this forced:* own
headers, since `service` has none; `:` in paths; several tokens per reader; handles; a signing key for Plex's seven-day
tokens; `renew`; `remember`; `effort`. Jellyfin fits with less: its Quick Connect code stays on the owner's server.

> Signing in to Plex always uses plex.tv, Plex's own service. WordPerch has no part of its own in between: each server
> makes up its own identifier. Plex then knows that a WordPerch server connects. Without plex.tv nobody can sign in, and
> tokens can't be renewed.

**A YouTube-style page.** It has a few items the admin typed in, and `ways: ["EMBED"]`. `page` gives the service's embed
address and its messages as data, so no plugin code reaches a device. *The contract had to change:* the messages became
data, and a page without them is still allowed. WordPerch neither ships nor supports such a plugin, and the contract has
no way to name a stream taken out of such a page. Its author answers for the service's terms.

**Where EMBED runs.** [Store compliance](store-compliance.md) forbids web views in the apps. So the page plays in a
frame in the web reader, and phones open it in their browser. TVs say "Watch on your phone". YouTube also requires a
Referer, so the service learns the server's name. The admin sees that before agreeing.

## Limits and threats

| Limit | |
| --- | --- |
| Items per source | 250,000 |
| Title, id, summary | 500, 500 and 10,000 characters |
| Playlist | 2 MiB, 20,000 parts |
| Playing at once | 8 per server, 2 per reader. Converting: 1 |
| A plugin's answer | 30 seconds |

| Way | A malicious plugin could | What stops it |
| --- | --- | --- |
| All | Give a harsh film a child's identifier or age | Highest age wins, clashes only suggest, new sources come last |
| All | Mark everything watched | It can write only for its own items. An admin can undo everything one source said |
| FILE | Name a file outside the folder | The host opens it by folder and stamp, follows no symbolic links, and sets the type itself, from a short list |
| STREAM | Reach other machines at home | Only the owner's address, or public addresses of declared hosts over https. Redirects are checked again |
| STREAM | Pass on a token | It has only handles, and the host fills them in only for the hosts declared for that secret |
| EMBED | Imitate a sign-in, or follow the reader | Declared hosts only, a sandboxed frame without pop-ups, top navigation, camera or microphone; messages from that origin only |
| CONTROLS | Start a film in a bedroom | Only on a reader's action, only on the screen they picked |
| Sign-in | Show a false page | Only a declared page, its host shown first, opened in the real browser, never on a TV |

A token that the owner's own server gave out goes only back to that server, whatever the manifest says. Beyond that,
handles protect against mistakes and leaks. They don't make a dishonest plugin honest: it can still declare a host of
its own and claim to need it. What protects there is the admin seeing the hosts, and the review of the plugin. A damaged
file can also attack a device's own decoder, which WordPerch can't prevent.

## What must be proved

`video_contract!` runs for every plugin: steady ids across pages and restarts, revisions that change, no item without a
complete list counted as gone, each declared capability answers, failures map, sessions close exactly once, no address
or token in any answer. A synthetic media server checks relaying, playlists, expiry, two readers with different rights,
and conflicts. Samples: `hello-video` (a folder), `hello-media-server` and `hello-embed`. All use generated clips.

## Stages

| | What the owner gets | Needs |
| --- | --- | --- |
| 1 | On the phone, link a book to a film. Its trailer, a file in a chosen folder, plays on the TV's Home card | TV Home |
| 2 | Watch films from folders: Library, player, Continue Watching, phone as remote, access per person | The pause view, device control |
| 3 | Series, collections, subtitles, search, two copies as one film | 2 |
| 4 | **Plex**, then Jellyfin: sign-in, streams, watched in step, music from the same plugin. The contract freezes | 3 |
| 5 | Films of books found by themselves, through Wikidata | 1 |
| 6 | Repacking, then converting | 2 |
| 7 | EMBED and CONTROLS, with samples | 4 |

Audiobooks ([#127](https://github.com/StevenBuglione/wordperch/issues/127)) share the pause view, `accounts` and range
sending. Neither waits for the other.

**Out of scope:** live TV, recording, downloads for the road, watching together across homes, DRM, getting video from
anywhere, extracting streams from web pages, and telling the reading assistant about films.

## Stage 1, as built

- **Linking.** On a book's page, *Details* has a row *Film or series* for people who manage libraries. They choose a film the
  plugin found, or type its title, year and identifier. A link names the film, not a file, so it stays when the plugin
  is removed and finds the trailer again later.
- **Routes.** Links are at `/api/v2/admin/screen/links`, films to choose from at `/api/v2/admin/screen/films`, and who
  may watch at `/api/v2/admin/video`. A TV asks once for all its trailers at `/api/v2/display/me/video/trailers`.
- **Addresses.** `play` answers with an address relative to the server, `api/v2/play/main?ticket=…`, so it also works
  under a path. Tickets live in memory, end after two idle minutes, and there are at most 4 for a reader and 16 in all.
- **The picture is a surface beneath the app.** Flutter leaves an opening in Home's background and draws the shade and
  the words over it. A texture was tried first: the app then redraws the whole screen for every picture of the film.
  With the surface it draws nothing while the trailer plays.
- **The app's window must be see-through for that, and only on Home.** The app always starts with a solid window. It
  opens the window when the server has a trailer, *Trailers on Home* is on and Home has been in front for half a second,
  so the change happens at rest. Another tab, a book, Focus or any page over Home makes it solid again at once. Flutter's
  own surface takes both states: a surface format and an order. A server without a trailer never opens it. A film that
  is watched full screen opens it too, for as long as its player is there. `couch_trailer_test.dart` walks the pages and
  names the one place that may ask.
- **Why only on Home.** On a real TV (Android 12, 32-bit), five rounds with each window: Home 12.8 % late frames
  see-through and 21.7 % solid, the Library 8.2 % and 1.4 %, Focus no difference. The rule set beforehand was at most 5
  points more. One round holds 109 of the Library's 158 late frames, so the number is rough. No trailer played in that
  measurement: what a playing trailer costs there, and how one starts, is still unmeasured.
- **When it stays still.** Besides the cases above: with a light theme or more contrast, and when the film doesn't start
  within 12 seconds. The decoder is given back when the light moves, Home is left or the app goes to the background.
- **The connection.** The TV asks Android right before a trailer starts, and none starts on a metered connection. On a
  simulated TV, one Wi-Fi network marked as metered kept the book's still card, and unmarked it played the trailer.
- **The plugin** is on the Plugins page like every other one: get, turn off, remove. Removing it keeps the files, the
  links and who may watch.
- **Which subtitle file belongs to which film.** *Video files* takes a file that starts with the film's name, such as
  `Tide (2020).en.forced.srt`, in the film's folder or a folder called `Subs` or `Subtitles` there, also in a folder of
  the film's name inside it. A film alone in its folder has every such file there, and an episode those with its number.
  What stands after the name tells the language (a code or a name), `forced`, and `sdh` or `cc`. Files that could belong
  to two films are left out. A film has at most 40.
- **Who may use the contract.** `plugins/draft/video.wit` is offered only to builds listed in
  `plugins/draft/allowed.sha256`. A new version of Video files needs its digest
  there, on the [shelf](plugin-collection.md) and in the review ledger.

## Stage 2, as built

- **Only with films.** The TV Library's *To Watch* with *Films* and *TV Series*, the phone's *Films & Series* and
  *Continue Watching* exist only while the reader may watch something. The page *Films and trailers* in the server's
  settings exists only while a video plugin is installed.
- **The bar above the tabs** shows what this reader last had open, a book or a film. *Continue Watching* says when a film
  was last watched (`lastWatchedAt`, absent once it is finished with no next episode), Home says when a book was last
  read (`lastReadAt`), and the later one is shown. Nothing is asked for more often because of it. Leaving a film shows it
  there at once. A tap on the film's title opens it paused at its place, and only *Play* beside it, or *Resume* in the
  bar's card, starts it. Opening a book, or *Show My Book Instead* in the bar's card, brings the book back until a film is
  watched again.
- **A film goes on in the bar.** Swiping the player down, or *Minimize*, shrinks the picture into the bar, where it keeps
  running through all tabs and pages. The bar then has pause and close. *Close* stops the film and saves the place, in the
  bar and full size alike. Opening or hearing a book ends it, since the bar can show only one of the two. A call pauses it.
  The next episode follows as it does full size, and where that would ask *Still watching?* the bar goes back to rest.
  `FilmRun` holds the one player and outlives the page that shows it. A browser has a single video element for a film,
  which stops when it leaves the page, so `FilmHands` moves that element from place to place in one frame. While no bar
  shows it, `FilmRoom`, which lies above all pages, draws it: for the few frames of a tab change exactly where the bar
  had it, and otherwise as one faint point. It must never be hidden with `Offstage` or an opacity of 0. Flutter then
  takes the element out of the page, and the browser pauses the film.
- **Opening the film draws only what can be seen.** Its black ground covers the page at 70 % of the way up
  (`FilmRoute.covered`). From there the page underneath is no longer drawn, and only then do the controls fade in. The
  player's glass buttons share their background in three `GlassGroup`s, by place. Measured on the Android emulator, on
  the way up with the film playing: at most 29 drawing layers a frame instead of 52, and about 1.6 GB of graphics memory
  at the peak instead of 3.0. The first opening does no work that later ones don't.
- **A running film can be paused on every page of Chats.** The bar rides on top of the message field, and stays above the
  keyboard in the list of chats. While someone writes with the keyboard up, or holds the phone sideways, `FilmCapsule` in
  the chat's header has the picture and pause instead. A chat opened on its own always has the capsule. The message field
  never grows over either of them. A film at rest leaves Chats as it was.
- **So can a book that is heard, and its music.** A chat's header has the book's cover and pause (`ListeningCapsule`), and
  the message field stays below it. The list of chats keeps the bar, also above the keyboard. `StillHeard` remembers that
  the book was heard on this page, so pausing it doesn't take the button away. A chat opened over the page being read has
  the music's cover and pause (`MusicCapsule`). A book that is open without sound leaves Chats as it was.
- **Whatever plays can be paused on every other page too**: Settings, a note being written, Search and the Library with the
  keyboard up. Each page opens inside a `SoundRoom`. Every bar and capsule with a pause announces itself there
  (`SoundControl`). When a page has none and something plays, the room floats the usual bar at its foot, above the
  keyboard, and tells the page how much space it takes. On a phone lying down with the keyboard up, the small capsule
  stands at the side, so the writing keeps its height. `SoundHost` passes on what plays. Sheets and menus that are open
  for a moment have no bar of their own. A TV has neither.
- **Home comes with its films.** Home, the films and *Continue Watching* are asked for at the same time, and Home waits up
  to a second for the last two, so nothing moves down after it has appeared. A later answer shows with the next Home.
- **On a wide Library** (web and iPad) they are a pill after *Listening*. It shows their posters in the order chosen for
  the books, at the width of a cover, and the search field then looks among them only.
- **Search on Library** finds films and series by the words of their titles, as rows such as *Film · 2019* after the
  authors, series and collections. The server decides what the reader may watch. Films that can't be reached leave the
  books' answer as it is, and a server without films isn't asked. The TV gives them a tab of their own and puts the
  first two among the top results.
- **Search** finds them the same way. Web and iPad have a *Films & Series* column beside *Books* and *Authors*, the phone
  adds the rows to *Also matching*, and the TV has the same tab as on Library.
- **Progress** is white for films. Gold stays for the place in a book. A poster shows a thin bar, and the time left
  stands in the line of facts.
- **Players.** Phone, iPad and web play inside the app. The TV uses Media3 on the same surface beneath the app as the
  trailers, so our own controls lie over it on every device. The phone offers a choice of sound where its system does.
- **Subtitles inside a film.** The TV shows those Media3 finds in the file. For phone, iPad and web the server reads the
  text tracks of an MP4 or MOV file (`tx3g` and `text`) in its isolated helper, and `GET
  /api/v2/play/{part}/subtitles` sends them for the ticket of the film that plays, never longer than it plays. Other
  kinds, and tracks inside Matroska and WebM files, are not read there yet.
- **Subtitle files beside a film** (`.srt` and `.vtt`) work on every device and with every kind of film. The plugin says
  which files there are, for which copy, in which language, and whether they are only for other languages (*forced*) or
  also tell the sounds. The answer to starting a film names them, and `GET /api/v2/play/{part}/subtitles/{track}` sends
  one as WebVTT, for the TV. Phone, iPad and web get them after the inner ones in the list above. Both ask for the film's
  own ticket, so who may watch and up to which age is checked as for the film. A file that has gone since is sent empty,
  so the film doesn't stop. Trailers have none.
- **Older text encodings.** The helper turns every file into UTF-8. It looks for a byte order mark, then for UTF-8 and
  UTF-16, and then takes the encoding its language was usually written in, such as Windows-1251 for Russian. Without a
  language it guesses from the letters. Styles, positions and fonts are dropped.
- **Subtitles are off until chosen**, for each film and episode.
- **The pause view** has *Info*, *Scenes* and *Continue Watching*. Scenes are the chapters in the file. One the reader
  hasn't reached shows its number and time, without a picture or a name.
- **No spoilers from a film.** On the page of an unfinished book, its film shows a picture and title only. The film's
  own page has the text.
- **A film that can't play** says what its file is, such as *The file is MKV with HEVC video and DTS sound*. If nearly
  every device plays that, it says the file may be damaged. The words come from what the server read in the file, so the
  app doesn't guess at the cause. A film whose picture the device can't show stops with that sentence. Android would
  otherwise play its sound under a black screen. When only the sound can't be played, the film runs. The TV says
  so once, and the phone beside the film's name. The browser and the iPhone don't report a missing sound, so nothing is said there.
- **Watch History** is a page of its own, from the clock on *Films & Series* and, on a wide Library, beside *Collections*
  while the films are shown. It lists what was watched by day, each film once a day. *Clear* empties the list and keeps
  every place. It is only on the reader's own devices, never on a TV, and is read only when it is opened.
- **Addresses.** In a browser, a film's page, *Films & Series* and Watch History open again after a reload, with
  Forward, or from a link.
- **The next episode** starts after ten seconds unless Back stops it, and never more than three in a row without a
  press.
- **Off the TV.** A reader can keep a film or series off every TV from their phone. TVs can't undo it.
- **Who can watch** is set for each folder when a plugin has several, else once for the plugin. A new folder belongs to
  those who may watch everything the plugin has.
- **Pictures** are a poster, backdrop or still beside the film. The server opens and shrinks them itself, so a plugin
  never learns when somebody looks. Without one, the film shows its title on a drawn card.

### Buttons outside the app

While a film is open, the lock screen, the notification and the buttons on headphones belong to it: play, pause, ten
seconds back and ahead, and the place. The track buttons on headphones go ten seconds too, because a double press is the
only way to skip with some of them. Nothing pressed there reaches the book or its music, also before the film's first picture and while it is paused. When the film is closed, the book is
shown again, paused at its place, if it was there before.

- `FilmOutside` (`lib/reader/watch/film_outside.dart`) tells the phone about the film and does what is pressed. Both
  players have one.
- On Android it is `NativeMusic.film()`. While one exists, the other players' notifications wait and their presses go to it.
  Taking the sound from a book arrives as `lost`, which a film never hears, so it can't pause itself.
- On iPhone and iPad it is `FilmNowPlaying`, which takes the place of the book's `NowPlaying`. The book's own music gives up
  the buttons through `NativeMusic.yieldToFilm`.
- A film pauses when the app leaves the screen or headphones are pulled out. Pressing play on the lock screen goes on with
  its sound.
- In a browser the buttons are the browser's own.

`test/native_music_test.dart`, `test/now_playing_test.dart` and `test/watch_test.dart` check this.

### The phone and the TV

The TV says what it plays in the same `PUT /api/v2/display/state` as its reading, with the mode `film` and a `film`: the
work, title, place, length, sounds and subtitles. It sends that only to a server whose `takes` lists `film`. An older one
hears `home`.

| Command | Does |
| --- | --- |
| `watch:<work>` | Starts or goes on with a film. Allowed from any page of the TV, and kept for 30 seconds |
| `seek:<seconds>` | Goes to a place |
| `sound:<id>`, `subtitles:<id>`, `subtitles:off` | Chooses a track |
| `pause`, `play`, `back`, `forward` | As for a book. Back and forward are ten seconds |
| `settle` | Pauses and saves the place |

*Watch here* sends `settle`, waits until the TV says the place is saved, and goes on from it on the phone. The TV stays
paused on the film, as it does with a book. Moving a film the other way pauses the phone, saves the place and sends `watch`.

## Sources and what is unproven

All read on December 25, 2026.

- Plex: [server API](https://developer.plex.tv/pms/), [signing in with tokens that
  expire](https://forums.plex.tv/t/931646).
- Jellyfin: [Quick Connect](https://jellyfin.org/docs/general/server/quick-connect/), [film
  names](https://jellyfin.org/docs/general/server/media/movies/),
  [codecs](https://jellyfin.org/docs/general/clients/codec-support/),
  [branding](https://jellyfin.org/docs/general/contributing/branding/): say "a Jellyfin client", don't use its name or
  logo as ours.
- YouTube: [required functionality](https://developers.google.com/youtube/terms/required-minimum-functionality),
  [policies](https://developers.google.com/youtube/terms/developer-policies), [player
  API](https://developers.google.com/youtube/iframe_api_reference).
- Players: [Media3 formats](https://developer.android.com/media/media3/exoplayer/supported-formats), [Media3
  releases](https://developer.android.com/jetpack/androidx/releases/media3), [iPhone
  17](https://support.apple.com/en-us/125089), [Flutter platform
  views](https://docs.flutter.dev/platform-integration/android/platform-views),
  [browsers](https://developer.mozilla.org/en-US/docs/Web/Media/Guides/Formats/Video_codecs).
- Law and data: [ffmpeg](https://ffmpeg.org/legal.html), [Wikidata P144](https://www.wikidata.org/wiki/Property:P144),
  [TMDB terms](https://www.themoviedb.org/api-terms-of-use), [App Store
  rules](https://developer.apple.com/app-store/review/guidelines/).

Unproven:

- Plex's terms of service couldn't be read directly. Search excerpts say the maker of a client answers for it, and that
  watching away from home needs a paid pass. **Someone must read them before a Plex plugin is published.**
- Whether trailers that Plex itself fetches from the internet can be played by another client.
- Whether Plex keeps a session alive without storing the place, whether managed profiles work with the newer tokens, and
  how a stopped conversion is cleaned up.
- YouTube documents its player's script, not the messages below it.
- What licence fees, if any, apply to a free, self-hosted converter.
- HDR under Flutter on a real TV, and what a playing trailer costs there.
- Stage 2 on a real TV, iPhone and iPad.
- Everything after stage 2. Those drafts parse together with today's plugin API, and that is all.
