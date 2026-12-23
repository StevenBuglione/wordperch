# __label__: a WordPerch background-music plugin

{{opening}}

## What runs today

A background-music plugin plays music while someone reads. It can **stream**: it sends the audio and the reader's own
device plays it. Or it can **control**: something else plays, and the plugin tells it what to do. It can do both.

This kind **runs today**. As generated it streams from a music server with the small API described in `src/server.rs`.
Change that file to speak your server's API.

| File | What it is | Change it? |
|---|---|---|
| `src/server.rs` | The server's requests and answers: lists, search, one item and its audio. | Yes: your server's paths, fields and formats. |
| `src/lib.rs` | The plugin, and the answers its tests run on. | When you add a capability, and to record your server's answers. |
| `plugin.json` | What owners read and approve: permissions, the server's paths, what is sent where, and what the plugin can do. | Yes: author, description, `music`, `service` and `data`. |
| `Cargo.toml` | The crate. | Only to add a dependency. |

## Say what it can do

`music` in plugin.json is the whole truth. WordPerch never calls something you didn't declare, and never shows readers a
button for it. It refuses to install a package that declares something it doesn't export.

| In `music` | What it means | What to write |
|---|---|---|
| `"plays": ["STREAMS"]` | It sends audio | `impl Stream`, and `stream` in `export!` |
| `"plays": ["CONTROLS"]` | It controls a player | `impl Player`, `control` in `export!`, and `"controls": ["PLAY", "PAUSE"]` at least |
| `"lists"`, `"searches"` | What `browse` answers | `impl Music` (always needed) |
| `"capabilities": ["ARTWORK"]` | Covers | `impl Artwork`, and `artwork` in `export!` |
| `"capabilities": ["METADATA"]` | Artist, album, length | `impl Metadata`, and `metadata` in `export!` |
| `"capabilities": ["DESTINATIONS"]` | Speakers or devices to choose from (needs `CONTROLS`) | `impl Destinations`, and `destinations` in `export!` |

Your plugin is never told what is read: no title, author, chapter or place. So it may ask for `storage`,
`folders:read` and `network:` permissions only, provides nothing else, and has no `book-detail` or `reader` view.

To play files the owner already has instead of a service's, ask for `folders:read` and add a `folders` section. The
`hello-folder` sample in the WordPerch repository is the smallest plugin that does.

Add only what your service really has. Without covers WordPerch draws a plain one from the title, and without details it
shows the title. The `hello-remote` sample in the WordPerch repository has every capability.

## Steps

1. **Learn your server's API** from its documentation: how it lists music, how it sends audio and how it refuses.
2. **Write the requests** in `src/server.rs`. List every path you call under `service.paths` in plugin.json; the server
   refuses any other. Open audio with `media::open`, which starts at any byte.
3. **Record your server's answers** in `host` in `src/lib.rs`. Never call a real service from a test.
4. **Fill in plugin.json.** `data` is what the owner sees before turning the plugin on.
5. Build, pack and check as below.

## The contract

`background_music_contract!` in `src/lib.rs` runs the SDK's contract tests on the answers you recorded. Name the same
capabilities there as in `export!`. They check that:

- What is listed can be found again, with the same kind and title.
- A track starts at any byte and its length is right.
- A refusal keeps its meaning: signed out, not found, busy (with its wait) and a service that is down.
- Each capability you declare answers, and one you don't is never needed.
- Choosing a destination starts nothing, and a destination that is gone is `DestinationGone`, never another one.

## Build, pack and check

{{build}}

## Forbidden

Review catches most of these. Never write code that does them:

{{forbidden}}
- **Starting music by yourself.** Only `Play`, `Resume`, `Next` and `Previous` may start it.
- **Moving music to another place.** If the chosen place is gone, answer `DestinationGone`.

## Limits

{{limits}}
- **Background music**: 100 items to a page, ids up to 500 bytes, covers up to 1 MiB as JPEG, PNG or WebP. Audio is
  MP3, M4A, FLAC, WAV, Ogg or Opus, and WordPerch never converts it.

## Sign and install

{{install}}

## Checklist

Each line names the test or check that fails when the rule is broken.

- [ ] The SDK's contract tests pass (`background_music_contract`).
- [ ] A crafted id never reaches the server (`a_crafted_id_never_reaches_the_server`).
{{checks}}

Beyond the tests, check these yourself:

- [ ] `data` in plugin.json is true for your service: what is sent, where, what is kept and who pays.
- [ ] `service.paths` lists only the paths the plugin calls.
- [ ] The author is named.
