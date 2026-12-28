# Background music while reading

**Part of [#113](https://github.com/StevenBuglione/wordperch/issues/113).** A reader can have music under their book.
All of it comes from plugins. The server has no music source of its own: files the owner already has are played by the
[Music files](#the-music-files-plugin) plugin ([#337](https://github.com/StevenBuglione/wordperch/issues/337)). WordPerch
has no account with a music service and no plugin for one.

This page covers the server, the contract, the plugin kit and [the app](#in-the-app) on phones, tablets, in a browser
and on a TV.

## The two ways to play

| | Streams | Controls |
| --- | --- | --- |
| Who makes the sound | The device being read on | Another app or device, such as a speaker |
| What the source does | Sends the audio | Takes commands: play, pause and so on |
| Who has the buttons | The app's own player | The app, for the commands the source declares |
| Examples | [Music files](https://github.com/StevenBuglione/wordperch-plugins/tree/main/plugins/wordperch-music-files), [`hello-music`](../../../plugins/samples/hello-music) | [`hello-remote`](../../../plugins/samples/hello-remote) |

A source may do both. The API says which, so an app has no code for a particular service.

## The contract

[`crates/music-api`](../../../crates/music-api) is the contract. Every plugin passes the same tests, `music_contract!`,
through [`crates/plugins`](../../../crates/plugins). [`crates/music`](../../../crates/music) keeps who may listen and
where each reader's music plays. Nothing in the server names one source.

Every source has the **required part**: list and search, find one item again, how it plays, what it declares, and one
set of failures (not signed in, not found, can't play, not supported, busy, unreachable, destination gone, failed).

The rest is optional. Each is a WIT interface of its own in [`plugin.wit`](../../../plugins/wit/plugin.wit):

| Capability | Interface | Adds | Without it |
| --- | --- | --- | --- |
| Artwork | `music-artwork` | A cover near the size asked for, up to 1 MiB, as JPEG, PNG or WebP | The app draws a plain cover from the title |
| Metadata | `music-metadata` | Artist, album, track and disc number, length, year, genre | Only the title is shown |
| Playback control | `music-control` | Play and pause at least. Next, previous, seek, volume, repeat and shuffle are declared one by one. Also what is playing now | The app plays the stream itself |
| Destinations | `music-destinations` | The places a controlling source can play, and choosing one | It plays wherever the service plays |

- **Undeclared means absent.** The server never calls a capability a source doesn't declare. The API doesn't offer it,
  and a request for it gets 409 `music_not_supported` without asking the source.
- **Declared means exported.** A package that declares a capability and doesn't export its interface isn't installed.
- **One answer is untrusted.** Titles, ids, numbers, pages and covers from a plugin are bounded and checked. A cover
  must begin like the image type it claims, as other plugin images must.

### Adding a capability later

1. An interface that shipped never changes. Neither do its records, variants and enums: adding a case to one breaks
   plugins that were built with it.
2. Something new is a **new interface** and a new name in the manifest's `music` section. The plugin API's minor rises.
3. A plugin's `apiMinor` is the least it needs. A plugin that also has a newer optional capability keeps the lower
   number, so it still runs on an older server.
4. A server ignores names in `music` that it doesn't know, and so does an app in the API's lists. The kit's `check`
   reports them, because in a new plugin they are usually typing mistakes.
5. Removing or changing a capability needs a new major version of the plugin API.

`crates/plugins/tests/earlier/hello-voice-2.2.wasm` is a plugin built with the kit before this change. The tests keep
running it.

**Why separate interfaces?** One record full of optional fields would have to change for every new capability, and a
changed record breaks every plugin that uses it. A component that lacks an interface is simply a source without that
capability.

## The Music files plugin

[`wordperch-plugins/plugins/wordperch-music-files`](https://github.com/StevenBuglione/wordperch-plugins/tree/main/plugins/wordperch-music-files) is installed, updated, turned off and removed like any other plugin.
It ships on the shelf, so the owner gets it under **Plugins** or from **Music**. Turned off or removed, no file plays
anywhere. It asks for two permissions: `folders:read` and `storage`. It can't use the network.

**Folders.** The owner mounts their files read-only and names the place with `WORDPERCH_SHARED_DIR` (`music-files` in the
state folder when it isn't set; `WORDPERCH_MUSIC_DIR` still works). They choose folders at the top of it, or all of it,
under **Music** or on the plugin's own page. The choice is for that one plugin. See [folders for any
plugin](#folders-for-any-plugin).

**What counts.** MP3, M4A (AAC or ALAC), FLAC, WAV, Ogg Vorbis and Opus, and M3U and M3U8 playlists. Files are sent as
they are: nothing is converted. Not every device plays every format, and the API gives each track's type so an app can say so.

**Looking for music** runs in the background: at the start, every minute, and at once when the owner asks or adds a
folder. A round reads for about 15 seconds, and the next one follows a second later while work is left.

- A round first lists names, sizes and dates, then reads the tags of what is new or changed. A track keeps its id when
  its file moves within the folder, so a reader's choice still works. A changed file stays in the lists but doesn't play
  until it has been read again.
- A playlist is listed once a song in it can be played.
- A folder that is unreachable or suddenly empty keeps what was known, and the owner sees why. An unplugged disk doesn't
  empty the library.
- A damaged file is counted and isn't tried again until it changes.
- An album is one album artist and title within one folder. Tracks that don't name an album artist, such as most WAV
  files, make an album of their own. Two copies of a file are two tracks.
- Covers come from the file, or from `cover`, `folder` or `front` beside it. They are drawn at the size asked for and
  aren't stored.
- At most 100,000 tracks and 5,000 playlists in one folder. A playlist file is at most 1 MiB and 10,000 lines.

**Its index** is in the host's [`records`](#an-index-for-any-plugin), not in the plugin's memory or key-value store.
Kept as one value, 20,000 tracks fit in a plugin's 16 MiB, but 50,000 didn't.

### Moving from the built-in music

Before #337 the server read the files itself. Migration V124 moves an installation that has a music folder:

- the folders, who may listen, and what each reader chose for books and chapters now name the plugin. Tracks, albums and
  playlists keep their ids;
- at the next start the server installs the plugin from the shelf, once, with exactly the two permissions above, because
  they cover only the folders the owner had already chosen. **Plugins → Updates** shows it under recent changes;
- the plugin reads each file again. What the server knew stays in the old tables until every folder has been read without
  a problem.

If the shelf can't be read, there is no music, the choices stay, and the server tries again at the next start. A plugin
the owner removes stays removed. An installation without a music folder gets nothing until the owner asks.

An older build doesn't open a database with this migration, as with [every migration](../WP-10-OPERATIONS.md#what-an-upgrade-keeps).
To go back, restore the backup from before the upgrade with its own build.

## Folders for any plugin

Three interfaces of plugin API 2.4 let anyone write a plugin that works from files. None of them is about music alone.
[`hello-folder`](../../../plugins/samples/hello-folder) is a small complete example: it plays the audio files of one folder.

| Interface | Permission | Gives |
| --- | --- | --- |
| `folders` | `folders:read` | The folders the owner chose for this plugin: list, look up and read their files, and tell the owner how far it is |
| `audio-files` | `folders:read` | What an audio file says about itself, and its cover, read by the server's own sandboxed helper |
| `records` | `storage` | Ordered, searchable lists for an index too large for the plugin's memory |

The manifest says what the owner chooses. The app draws the page from it, so the plugin has no screen of its own:

```json
"permissions": ["folders:read", "storage"],
"folders": { "label": "Music folders", "help": "Choose folders with MP3, M4A, FLAC, WAV, Ogg or Opus files." }
```

- **Only what was chosen, and only reading.** A plugin gets an id and a name for each folder, and paths inside it. It never
  gets the server's own path, there is no call that writes, and WASI stays off. A folder chosen for one plugin doesn't
  exist for another.
- **Staying inside.** Every open starts from the chosen folder and goes down one name at a time, and refuses a symbolic
  link at each step. Hidden names, control characters, devices and pipes are skipped.
- **Never the server's own files.** A folder that holds the server's state, backups, plugins or key isn't offered and can't
  be read, even if `WORDPERCH_SHARED_DIR` names a folder around them. `music-files` in the state folder is the exception
  the server makes for itself, and nothing else in the state folder is.
- **The file must still be the same.** Each file has a stamp made of its device, inode, size, date and change time.
  Reading compares all of them, and again while it reads. The change time can't be set by hand, so a file made to look
  like the old one is caught too.
- A plugin with `folders:read` has a schedule for looking. The host runs it at once after a change to the folders, and
  again after a second for as long as the plugin reports files waiting.

**Tags are untrusted input.** They are read as PDFs and comics are, in `wordperch-content-helper`: a process of its own
with an empty environment and limits on memory, CPU time, time and output. It reads them with
[`symphonia`](https://github.com/pdeljanov/Symphonia) 0.6, which is pure Rust under MPL-2.0. Its decoders are left out,
because nothing is decoded. The architecture tests keep it out of the server. If a group of files stops the helper, the group
is halved until only the guilty file is left. `lofty` reads more kinds of tag, but it depends on `paste`, which is
unmaintained, so `cargo deny` refuses it. Symphonia drops the tags of a WAV file after reading them, so
`crates/content-helper/src/audio/wave.rs` reads its `INFO` list. An ID3 tag inside a WAV file isn't read.

**Hard links are read like any other file**, because many download programs keep music that way. A hard link can point at
any file on the same disk and nothing about it says so. Three things make that safe: the owner chooses the folder, the
mount is read-only, and the Music files plugin lists and sends a file only once the helper has read that very file as
audio. If a stamp differs, the answer is 429 `music_busy` until the plugin has read the file again. Making another hard link
to a song changes its change time, and a disk can get another device number after a restart. The next look then reads those
files again.

| Limit | Value |
| --- | --- |
| Folders chosen for one plugin | 20 |
| Depth and path | 32 folders, 2,048 bytes |
| Names looked at in one folder | 250,000 |
| Files open at once in one call | 8, read 64 KiB at a time |
| Text from a tag | 300 characters |
| Files in one helper | 64, with 512 MiB of memory and 30 seconds |
| Covers drawn at once | 2 |
| Listeners at once, every source together | 64, the last 16 only for readers with fewer than four open |

### An index for any plugin

`records` holds named lists. Each entry has an id, a place in the order, words to search and a value. `write` makes up to
5,000 changes together or none of them. `page` reads on from the entry before, and `search` finds entries that hold every
word. A plugin keeps at most 1,500,000 entries.

It is for an index the plugin can make again. It isn't put back when an update goes back to the version before, and
settings or anything a reader made belong in `storage`.

## Streaming

`GET /api/v2/me/music/{source}/items/{item}/audio` answers range requests: 206 with the part asked for, 416 past the end,
and `If-Range` with the track's tag. The file is read 64 KiB at a time, as the listener takes it. When the listener
leaves, reading stops. For a plugin the request to its service stops too.

A stream ends at once when the owner takes the reader's access away.

## Who may listen

- **Nobody, until the owner says so**, for each source and each reader. A source a reader may not use isn't in their list
  and answers as if it didn't exist.
- Only signed-in readers, and a TV paired to one of them. A TV has the same lists, player and choices under
  `/api/v2/display/me/music`, for its own reader and only while that reader may listen. It can't choose or leave a place to play, or open
  the owner's page.

## What a plugin and an AI may know

**A music plugin is an outside party.** It gets the lists and searches a reader asks for, the track to play, and the
playing commands. It never gets the book's title, author, chapter name or id, or the reader's place, whether or not the
book is private from AI. A test plays through a private book and an open one, and the service must hear the same.

- No `music` interface has a parameter for any of these. A test lists every parameter, so adding one needs a decision.
- The server compares chapters itself. The plugin hears only "play this" or "pause".
- A plugin that provides `background-music` may ask only for `storage`, `folders:read` and `network:` permissions, and provides nothing
  else. Without this it could also ask for `events:chapter.completed` or `library:read`, or read aloud, and learn the
  book that way. It can't have a view on a book or in the reader either.
- The service still sees **when** a track starts. Someone who gives each chapter its own track lets the service see when
  they turn to it, but not which book or chapter it is. A search goes to the service as the reader typed it, so an app
  must never fill in a book's title.

**No AI hears about music.** No MCP tool, chat tool or prompt reads the music tables, for a private book or any other, and
music operations aren't open to script keys. Tests call every tool with music chosen and look for it. If a tool ever
shares music, it must leave private books out as every other tool does.

## A reader's choices

A reader chooses music for a book, and for a chapter or a run of chapters. "No music here" is a choice of its own. It
differs from having chosen nothing, which falls back to the book's music.

- Choices are tied to the book and its chapters as bookmarks are. In a new edition a chapter's choice follows its text, or else a
  chapter with the same heading. One that can't be placed is kept but not used.
- The title is stored with the choice, so a reader still sees what it was when the file or plugin is gone. The API marks it
  as not available, and the book stays silent.
- Music for a book is off until the reader switches it on. Choosing music doesn't switch it on. An import never does.
- **"Use for this book" must do both.** The button in the app sends the choice and `"on": true` in one
  `PUT /api/v2/me/books/{book}/music`, so a reader who presses it hears that music. Without `on`, the choice is saved and
  the book stays silent. A switch for the book alone sends only `on`.
- Choices are in the reader's export, are restored from it, and go with their account or when they forget the book.

`POST /api/v2/me/books/{book}/music/chapter` says the reader moved to another chapter. The server compares the two
chapters' music. The same music is left alone, so moving back and forth doesn't restart it. For a streaming source the app does the
change, at the end of the track or with a short fade. For a controlling source the server starts the next music only if
the reader switched music on for this book, theirs was playing and their place is still there.

## Places to play

A destination acts on something outside WordPerch, so the server keeps the rules, not only the app.

- A destination belongs to **one source and the one reader who chose it**. Anyone else gets 409 `music_destination_busy`
  and can't see or control what plays there. A place nobody used for 12 hours can be chosen again.
- Choosing a place starts nothing. Only the reader's own play or resume does, and the chapter change above.
- **A lost destination is never replaced.** The API answers 409 `music_destination_gone` and names it. If it comes back
  still playing, the server pauses it until the reader plays again.
- Changing or leaving a place pauses the old one. So does losing access.

## In the app

`MusicDesk` asks for the reader's sources once. No source, an older server or a saved copy read offline means no control,
no row and no further request.

Phones, tablets and browsers share the same screens. A TV has [a panel of its own](../../../apps/flutter/lib/reader/couch/music.dart):
play or pause, next, volume, turn off, and the playlists and albums. It opens from Music, which is under More while a
recording plays. Folders, music for one chapter and places to play
are chosen in the other apps. In a browser the page's own audio element plays the music
([`web_music.dart`](../../../apps/flutter/lib/speech/web_music.dart)). A browser that doesn't let a page set the volume,
such as Safari on an iPhone, pauses the music while Listen speaks instead of lowering it.

| Part | Where |
| --- | --- |
| Rules with no screen or network: what is due in a chapter, what a source can do, how loud | [`lib/domain/music.dart`](../../../apps/flutter/lib/domain/music.dart) |
| The API, covers and ranges | [`lib/data/music_shelf.dart`](../../../apps/flutter/lib/data/music_shelf.dart), [`track_stream.dart`](../../../apps/flutter/lib/data/track_stream.dart) |
| The phone's own player | [`lib/speech/native_music.dart`](../../../apps/flutter/lib/speech/native_music.dart), `MusicBridge.swift`, `MusicBridge.kt` and `MusicService.kt` |
| When music plays for the open book | [`lib/reader/music/reading_music.dart`](../../../apps/flutter/lib/reader/music/reading_music.dart) |
| Screens, shared with Studio | [`lib/reader/music`](../../../apps/flutter/lib/reader/music), [`lib/reader/admin/music.dart`](../../../apps/flutter/lib/reader/admin/music.dart), [`plugin_folders.dart`](../../../apps/flutter/lib/reader/admin/plugin_folders.dart) |

**When it plays.** `ReadingMusic` keeps one wish (the reader wants music) and a set of reasons to hold it. Music sounds
only with the wish and no reason left.

| What happens | Music |
| --- | --- |
| A book opens with music switched on | Starts on this phone. Not if it was paused earlier in this run, another app is playing or a screen reader is on |
| The same, for a source playing on a speaker | Nothing starts. If the speaker already plays this book's music, the app shows it |
| Listen speaks | Lowered. A source with no volume pauses instead |
| Live voice, a call, another song being tried in the picker | Pauses, then comes back |
| Headphones come out | Pauses until the reader presses play |
| The reader leaves the app | Carries on for a minute, then fades. It keeps going if Listen is speaking or the reader presses play on the lock screen |
| The reader comes back | Plays again, after the app lock is opened |
| The book closes | Stops, on a speaker too |
| A chapter with other music | Changes with a slow fade, 1.2 seconds after the reader settles there |
| The connection drops | Plays what it holds (about 3 MiB ahead), waits and carries on from the same byte |
| A track can't be played | The next one plays. If none can, one line says so and the choice stays |

**Where it plays.** Choosing a place pauses the old one and starts nothing. The app never moves music by itself: a place that
stops answering stops the music, and the reader picks this phone or another place.

**The phone's player gets no address and no sign-in.** It asks the app for each range, and the app fetches it in the
reader's own session. The lock screen shows the track, the artist and the cover, never the book. While Listen is on the
lock screen, the book keeps it. On iPhone, music never changes or closes the audio session of a live voice conversation.

**On Android** a `mediaPlayback` foreground service runs while music sounds and drops to an ordinary notification when it
pauses. A phone call that only interrupts it doesn't end the service, because Android wouldn't let the app start it again
in the background.

## Writing a plugin

```bash
wordperch-plugin new background-music my-music
cd my-music
wordperch-plugin test
```

To play from files instead, start from [`hello-folder`](../../../plugins/samples/hello-folder) and read [folders for any
plugin](#folders-for-any-plugin).

The template streams from a small stand-in music server and passes every check as made. Its `AGENTS.md` explains each step. In
`plugin.json`, `music` says what the plugin can do:

```json
"provides": [{ "contract": "background-music", "version": 1 }],
"music": {
  "plays": ["CONTROLS"],
  "lists": ["ALBUMS", "PLAYLISTS"],
  "searches": true,
  "capabilities": ["ARTWORK", "DESTINATIONS"],
  "controls": ["PLAY", "PAUSE", "VOLUME"]
}
```

Write one trait for each part, name the same parts in `export!` and in the tests:

```rust
wordperch_plugin::export!(MyMusic, music, control, artwork, destinations);
wordperch_plugin::background_music_contract!(host, control, artwork, destinations);
```

The plugin reaches only the address the owner enters, through the host, which adds the key. `media::open` streams a large
file from any byte without holding it in the plugin's memory. There is no command to stop: "off" is a pause.

## Verification

- `music_contract!` runs on the Music files plugin with real generated files, and on plugins with none of the capabilities,
  with each one alone and with all of them.
- `crates/plugins/tests/music_files.rs` covers symbolic links, hard links, swapped files, damaged files, odd names, copies
  and playlists. `crates/plugins/tests/folders.rs` checks every limit and refusal of the new interfaces with a plugin that
  tries to get around them. `crates/store/tests/data_migrations.rs` checks the move from the built-in music.
  `crates/content-helper/tests/audio.rs` reads every format.
- `crates/http/src/api/music/tests` covers access, ranges, dropped listeners, destinations, chapter changes and a paired TV.
- `crates/server/tests/reading_reader_data/music.rs` exports the music of a book and its chapters, restores it on another
  server, and deletes it with the book or the account.
- `crates/http/src/api/marketplace/tests/updates/music.rs` updates an older Music files plugin from the Plugins page and goes
  back. The folder and its listeners stay. `music_files.rs` checks that another version keeps every song and reads none again.
- The conformance suite does the same against a running server with the real helper, and with the controlling sample.
- `apps/flutter/test/reading_music_test.dart` runs every row of the two tables above against a stand-in player. Beside it,
  `track_stream_test.dart` cuts and changes files, `native_music_test.dart` checks the phone's channel, and
  `music_pages_test.dart` goes through the screens in English and Spanish at 200% text, and `tv_music_test.dart` through
  the TV's panel.
- `tests/integration/flutter_music.py` runs the app's own code against a real server: it gets the plugin and
  adds a folder as the owner, picks an album, plays it and compares every byte with the file, then loses access.
- `tests/integration/flutter_music_browser.py` moves the song's place and the volume in Chromium and WebKit the way a
  screen reader does, listens to the browser's own player, and reads the volume again after a reload. It is run by hand.
- `tests/integration/music_files_upgrade.py` moves an installation from the last server with built-in music to this one,
  with both real servers. It is run by hand.
- `tests/integration/flutter_music_apple.py` plays generated tones in an iPhone simulator, from the same server through a
  tunnel. It is run by hand on the Mac, and its first lines say how. It reads the real player, its volume, the lock screen's
  information and the audio session while the app plays, pauses, goes to the next track, reads aloud, is interrupted, has a
  live voice conversation and closes the book. It passed on December 23, 2026 on iOS 26.5.
- `tests/integration/music_scan.py` measures a large folder. It is run by hand.

On December 23, 2026 it compared the last server with built-in music and this one, in turn and four times each, on a shared
32-thread build machine that was busy with other work. Both read the same 20,000 generated tracks (491 MiB, three in four
with a cover). The table gives the fastest and the slowest of the four:

| Measured | Built in | Plugin |
| --- | --- | --- |
| Every tag read, from choosing the folder | 9.3 to 62 s | 8.0 to 45 s |
| A look that finds nothing new | 0.18 to 0.77 s | 0.24 to 1.6 s |
| First page of tracks | 0.4 to 2.0 ms | 2.1 to 2.9 ms |
| Albums | 1.8 to 8.8 ms | 2.0 to 2.9 ms |
| A search that finds one song | 10 to 27 ms | 13 to 14 ms |
| A search that finds many | 17 to 37 ms | 3.1 to 4.2 ms |
| A cover | 9 to 281 ms | 11 to 20 ms |
| Start of a stream | 0.4 to 0.8 ms | 1.0 to 2.6 ms |

Every call to the plugin costs a millisecond or two, which shows in the first page and the start of a stream. Lists and
searches make up for it. All the names are in the list after about 3 seconds, before the tags are read; built in, the list
was complete only at the end. Reading added at most 6 MiB to the server's memory (4 MiB built in), and the helper that
reads the tags used 8 MiB.

The plugin alone read 100,000 tracks (2.4 GiB) in 73 s. A search took 30 ms, the other pages under 5 ms, and the server
used 235 MiB, as before the read.

The files had just been written, so they came from the disk's cache. A slow disk or a network share will take longer.

**Not verified:** a real music service or speaker, a music folder on a network disk, sound from a real phone (the lock
screen's own buttons, phone calls, headphones, a live voice conversation with the microphone, long playback with the screen
off) and which phones play Ogg and Opus. In the simulator the interruption was a notice the check sent itself.
