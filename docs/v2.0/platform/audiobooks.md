# Audiobooks

The server finds the audiobooks in a [folder library](folder-library.md), lists them for the readers who may open that library, sends their files to a phone, a browser or a paired TV, and keeps each reader's place. This is part of [#127](https://github.com/StevenBuglione/wordperch/issues/127). The app's player is [described below](#the-player). No screen opens it yet.

An audiobook and an ebook of the same work are two separate entries, even in one folder. Nothing here pairs them, compares their chapters or chooses a narrator. The tables allow several recordings of one audiobook, so that can be decided later without moving anything.

## Which files

MP3, M4A, M4B, FLAC, Ogg, Opus and WAV are read. [The content helper](rust-server.md) opens them, never the server itself, and reports the title, people, length, cover and chapter marks. Our audio library reads the chapters of MP3, Ogg and Opus files. It doesn't read those of M4B or FLAC, so the helper has two small readers of its own for them:

- M4B and M4A: the chapter list and the chapter text track. The list is used when a file has both.
- FLAC: `CHAPTER001` comments and their names.

**Copy-protected files** (AA, AAX, AAXC, and M4B or M4A files that say they are encrypted) are listed with the state `protected`. They can't be played, and WordPerch doesn't try to unlock them. A file the helper can't read is `unreadable`. If only some files of a book can't be used, the book plays without them and `leftOut` says how many are missing.

## Which files belong together

- An M4B or protected file is a book of its own, unless its name says it is a piece ("Part 2", "1 of 3").
- Other files in one folder with the same album are one book. Files without an album join the only album beside them. If there are none or several, they are a book of their own.
- Folders named after discs ("CD 1", "Tide CD2") count as one folder.
- A file without an album directly in the library's root folder is a book of its own.

Files play in the order of their disc and track numbers if every file has one and no two are the same. Otherwise they play in the order of their names, with 2 before 10. A file without chapter marks is one chapter.

The author is the author tag, or else the album artist, or else the artist. The narrator is the narrator tag, or the composer or writer if that is someone other than the author. Many audiobooks name the narrator there. The description is kept as plain text, without its HTML.

## When folders are read

A folder's audiobooks are looked at on every fifth pass of the folder worker, about every five minutes, and with **Scan now**. Only files that are new or changed are opened. While more files wait, the next look comes after two seconds. Removed books leave the list. A reader's place is kept in case the book comes back.

## Listening

| Request | Answer |
| --- | --- |
| `GET /api/v2/me/audiobooks` | The audiobooks this reader may open, with their places. `offset` and `limit` page through them. |
| `GET /api/v2/me/audiobooks/{id}` | Its files ("parts"), chapters and `version` |
| `GET /api/v2/me/audiobooks/{id}/cover` | The cover inside the first file, or else a `cover`, `folder`, `front` or `poster` picture beside it, as a JPEG |
| `GET /api/v2/me/audiobooks/{id}/parts/{part}` | One file as it is. `Range` and `If-Range` work, so playing can start anywhere. |
| `GET` and `PUT /api/v2/me/audiobooks/{id}/place` | Where the reader is |

A paired TV has the same routes under `/api/v2/display/me/audiobooks`, for the reader it is paired with. Files are never converted. The server checks the reader's access again every 30 seconds while it sends one. It sends at most 64 at a time and answers `audiobooks_busy` beyond that.

## The place

A place is a part and a time in it. Saving one uses the check reading positions use: the client says which revision it last saw, and if another device saved since, the server refuses with `checkpoint_changed` and says where that device is. Sending the same save twice counts once.

A place also names the `version` of the file list it was made from. If files were added, removed or changed, the server refuses it with `audiobook_changed`, and the client loads the audiobook again. When the server sees such a change, it moves the saved places to the same file's new position. It knows a renamed file by its size and its first and last 64 KB.

## The player

`RecordedBook` (`apps/flutter/lib/reader/listening/recorded_book.dart`) is the recorded source behind the [Listen controls](../../contributing/flutter-architecture.md#what-listen-plays). It has the same player underneath as background music, one for each sound, so both can play at once.

- It loads one file at a time and starts the next when one ends. Nothing is loaded before the reader presses play.
- Skipping goes back 15 seconds or forward 30, across files if needed. The timeline covers the chapter. If the server doesn't know a file's length, the player's own is used once the file is open. Until then there is no timeline.
- Speeds go from 0.8 to 3 times and are kept on the device, apart from the reading voice's speed.
- "End of chapter" stops exactly there and leaves the place at the start of the next one.
- If no sound comes for 1.2 seconds, it says that it is preparing.
- A call pauses it and gives it back afterwards. Unplugging the headphones only pauses it.

It saves the place every 30 seconds while it plays, on pause, after a move and when it is closed. If the reply is lost, it repeats the same save under the same key.

If another device is more than 30 seconds further on, the player says which device and when. It stays where it is and saves nothing until the reader chooses. A device that was behind is saved over. When the app comes back to the front, a paused player asks the server for a further place.

If the server answers `audiobook_changed`, the player loads the file list again. If the file being played is still in the same position, it goes on without a break. If it moved, it is loaded again at the same second. If it is gone, the player goes to the server's place.

On Android the book is shown in the notification area while it plays, on an iPhone on the lock screen. The page has to ask for that with `showOutside`.

Choosing music for an audiobook isn't possible yet, because the music choices belong to an open ebook.

## Music under an audiobook

`python3 tests/integration/flutter_two_sounds.py` plays a generated book and generated music at once in the reader's own audio player and checks that both advance and that stopping one leaves the other playing. It also starts a second file partway in at triple speed. On 25 December 2026 it passed in Chromium 156, WebKit 27.2 on Linux, the Android phone and TV emulators, and the iPhone simulator. It has not run on a real iPhone or a real TV. WebKit on Linux needs GStreamer's base and good plugins on `GST_PLUGIN_SYSTEM_PATH_1_0`.

## Code and checks

- [The contract](../../../crates/audiobooks-api), [scanning, grouping and places](../../../crates/audiobooks), [routes](../../../crates/http/src/api/audiobooks.rs) and [the helper's readers](../../../crates/content-helper/src/audiobook.rs).
- `tools/dev/cargo nextest run -p wordperch-audiobooks -p wordperch-content-helper` and `tools/dev/cargo nextest run -p wordperch-http audiobooks`.
- `flutter test test/recorded_book_test.dart test/recorded_place_test.dart test/recording_test.dart` in `apps/flutter`.
- `python3 tests/integration/audiobooks.py --player` runs the app's player on a real server, as a phone and as a paired TV.
- The test files are generated tones: see [the fixtures](../../../tests/fixtures/README.md).
