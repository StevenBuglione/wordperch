# Audiobooks

The server finds the audiobooks in a [folder library](folder-library.md), lists them for the readers who may open that library, sends their files to a phone, a browser or a paired TV, and keeps each reader's place. This is part of [#127](https://github.com/StevenBuglione/wordperch/issues/127). The app's player is [described below](#the-player).

## Among the books

An audiobook is a book. It stands in the library, search, collections and on the pages of its author and series, and it is on Home while the reader is in it. Its square cover is shown whole. Small covers in lists have a headphones sign. Large ones don't, because the play button, "Read by" and the time say it already. **Listening** shows only books that can be heard. The numbers of a recording are its own: "2 h 10 min left" is counted from the reader's place in it.

A book has a `recording` in the API when the reader may open one. `alone` says that there is no text of it. Opening such a book shows its page with **Listen**, the length, the narrator and the chapters. With both, opening the book goes to the text and Listen plays the recording.

The server puts a recording and a text together only by an ISBN that both name, or when an admin says so. It never guesses from a title. An admin meets the question in two places:

- **Tidy up** asks "Same book?" and shows both covers side by side. The answer can be taken back there.
- The menu on the recording's own page has **Add to the book I have…**.

A server without a single recording pays nothing noticeable for them: each part of a page first looks into the index of recordings (`any` in `crates/library/src/recordings.rs`) and stops there when it is empty. The answer isn't kept anywhere, so it is right as soon as the first recording comes or the last one goes.

Several recordings of one audiobook have a place in the tables, but nobody can choose between them yet.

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

If the names of all chapters begin with a number that counts through them in order from 0 or 1, as in "01 Down the Rabbit Hole", the number is left out. Any other number stays. `audiobook_chapter` keeps the names as the file has them.

The author is the author tag, or else the album artist, or else the artist. The narrator is the narrator tag, or the composer or writer if that is someone other than the author. Many audiobooks name the narrator there. The description is kept as plain text, without its HTML.

## The order of a series

The series is the `series` tag or else the movement name. The number in it is read from the first of these that has one:

1. a tag called `series-part` or `series_part`, `seriespart`, `series_index`, `series-index`, `series_sequence` or `series_position`,
2. the movement number (`MVIN`, `MOVEMENT` or iTunes' own),
3. a grouping that names this very series, as in "The Perch #2",
4. a tag called `part`.

Only a plain number counts, such as `2`, `2.5` or `#04`. A range, a movement 0 or a word doesn't, and neither does a number in a title. If the files of one book tell different numbers, it has none, because then they number the files. WordPerch never shows a number that nobody wrote.

Books with a number come first, in the order of their numbers. The others follow by title, with 2 before 10. Texts and recordings in one folder library are ordered together. A number an admin gives on a book's **Details** page goes before the file's, also after the file changes. The page of the series, the next book, the author's page, Home and a TV all use this order: [one rule](../../../crates/library/src/catalog/spot.rs) in the library, and [the folder library](../../../crates/folders/src/provider.rs) for the place of books without a number. Other libraries keep the order they give their own books, and only numbers go before it.

Build 290 reads the files that name a series once more, to get their numbers.

## When folders are read

A folder's audiobooks are looked at on every fifth pass of the folder worker, about every five minutes, and with **Scan now**. A folder the worker hasn't met since the server started is looked at on its next pass, within a minute. If a reader plays a file that has changed or gone since the last look, the answer is `audiobook_changed` and that library is looked at right away, at most once every five seconds. Only files that are new or changed are opened. While more files wait, the next look comes after two seconds. When the program that reads the files fails, that says nothing about the file, so the file is tried again at the first look after 1 minute, 10 minutes, 1 hour and 1 day. After five failures it counts as unreadable until it changes. A file the program did read and couldn't make sense of isn't tried again. Until a changed file is read, its book stays as it was. Removed books leave the list. A reader's place is kept in case the book comes back.

## Listening

| Request | Answer |
| --- | --- |
| `GET /api/v2/me/audiobooks` | The audiobooks this reader may open, with their places. `offset` and `limit` page through them. |
| `GET /api/v2/me/audiobooks/{id}` | Its files ("parts"), chapters and `version` |
| `GET /api/v2/me/audiobooks/{id}/cover` | The cover inside the first file, or else a `cover`, `folder`, `front` or `poster` picture beside it, as a JPEG |
| `GET /api/v2/me/audiobooks/{id}/parts/{part}` | One file as it is. `Range` and `If-Range` work, so playing can start anywhere. |
| `GET` and `PUT /api/v2/me/audiobooks/{id}/place` | Where the reader is |

A paired TV has the same routes under `/api/v2/display/me/audiobooks`, for the reader it is paired with. Files are never converted. The server checks the reader's access again every 30 seconds while it sends one. It sends at most 64 at a time and answers `audiobooks_busy` beyond that. The last 16 places are for readers who have fewer than four files open, so one phone that downloads many files can't shut others out. [Music](background-music.md) has 64 places of its own and the same rule.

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

If another device is more than 30 seconds further on, the player says which device and when. A device whose own place is the end of the recording also asks when the other place is an earlier one. It stays where it is and saves nothing until the reader chooses. A recording that plays on in the bar or the corner, with its page closed, doesn't ask. It keeps its own place. A device that was behind is saved over. When the app comes back to the front, a paused player asks the server for a further place.

If the reader has started the audiobook again on another device, the player always asks, wherever the two places are and however old its own is. It says that this audiobook was started again and offers the new place. This also holds for a recording that plays with its page closed: it pauses, and the page opens to ask. See [a new reading](offline.md#a-new-reading).

If the server answers `audiobook_changed`, the player loads the file list again. If the file being played is still in the same position, it goes on without a break. If it moved, it is loaded again at the same second. If it is gone, the player goes to the server's place.

A file that changed since the server's last look can't be played until it is read again. The player then says so in the line of the chapter, keeps the cover, asks every two seconds, and goes on at the same place by itself. After three minutes, or when the reader pauses, it stops asking. A download waits in the same way.

On Android the book is shown in the notification area while it plays, on an iPhone on the lock screen. `playBook` asks for that with `showOutside` when it opens the book.

Hearing a recording to its end marks the book as finished, as the button at the end of a text does, so its page and the statistics know the day. Playing it again from the beginning clears the mark and keeps the day in the statistics. If the recording ends without the server, the device keeps the time it ended and sends it later, once, so the statistics get the real day.

After going to another device's place, `goBack` returns to the place the reader left and saves it.

When a recording has played to its end, the player goes on with the next book of its series, in the bar as well as on its page. A timer that is still running goes along. Nothing follows if there is no series, if the series has no next book, if a book in between is missing, or if the next one has no playable recording or was heard to its end. Nothing follows after "End of chapter" either, or without a connection. `playBook` decides this with the [next-issue route](../../../crates/http/src/api/detail/next.rs), and `HeardDoor.follow` puts the next recording in place of the ended one.

## Correcting chapters

An admin has "Correct chapters…" in the More menu of a recording, in the book's menu and in the player. Each chapter can be renamed, started at the current moment of the player, or removed, and the last correction can be taken back until none is left. Everyone sees the corrected chapters. The audio file is never changed.

- A removed chapter becomes part of the one before it, or of the next one if it is the first of its file. A file always keeps one chapter, and its first chapter always starts at the beginning.
- `audiobook_chapter` keeps what the files say. `audiobook_chapter_correction` keeps the corrections in order, each for the content of a file and the chapter's position in it. So they survive a file that is renamed, moved, or away for a while, and no longer apply when the file's content changes.
- `GET` and `POST /api/v2/admin/audiobooks/{audiobook}/chapters` read and correct them. A correction names the `version` and `revision` it was made for. If another one came first, the answer is `audiobook_changed` and nothing is corrected.
- The music a reader chose stays with its chapter when another one is removed.

## Which device plays which format

Files are sent as they are, so the device has to know the format. `python3 tests/integration/flutter_two_sounds.py formats` plays a generated 12-second book in each format through the reader's own player. It waits three seconds, jumps to two chapters and listens for the end. On 26 December 2026:

| | M4B, M4A | MP3 | FLAC | Ogg Vorbis | Opus |
| --- | --- | --- | --- | --- | --- |
| Chromium 156 | plays | plays | plays | plays | plays |
| WebKit 27.2 on Linux, with GStreamer | plays | plays | plays | plays | plays |
| Android 16 phone emulator | plays | plays | plays | plays | plays |
| Android 16 tablet emulator (27 December) | plays | plays | plays | plays | plays |
| Android 16 TV emulator | plays | plays | plays | plays | plays |
| iPhone simulator, iOS 27.2 | plays | plays | plays | **no** | plays |
| Safari in that simulator | opens | opens | opens | **no** | opens |

WebKit on Linux decodes through GStreamer, so it says nothing about Safari. `tests/integration/safari_formats.py` therefore asks Safari itself. Nothing can touch its page, so it shows that a file opens and moves to a chapter, and not that it is heard. No real phone, tablet or TV has been tried, and WAV isn't in this check.

Only Ogg Vorbis and Opus are in doubt. `playsHere` asks about one of them when a list, a book's page or the player shows a recording in it, once for each until the app is started again. Nothing is asked at the start, and nothing at all in a library without such recordings. `FormatCheck` finds the answer without playing anything:

- **iPhone and iPad:** the app looks for the decoder in the system's own list. No player is made and the sound session isn't touched. iOS calls Ogg Vorbis playable, so that answer isn't used.
- **Browsers:** `canPlayType` is asked first, and "probably" and an empty answer settle it. Safari says "probably" for Ogg Vorbis and then can't open it, so a yes from an Apple browser doesn't count for this format. Only when the answer is open is a silent file opened, muted and never played, after a silent M4A has shown that the browser opens sounds at all.
- **Android:** plays them all and isn't asked.

No answer within two seconds means unknown. The page never waits, and an unknown format keeps its Listen button. For a format that doesn't play, Home, the book's page and the player say so in place of Listen. A book that also has a text opens as a text. `format` in a book's `recording` names the format its files share, and is missing when they differ.

On 26 December 2026 another app played a tone on the Android phone emulator while WordPerch was opened, found an Ogg and an Opus recording in Search and showed the Ogg one's page. The other app kept the sound and went on until Listen was pressed. On a real iPhone, still to be tried with a library that has a recording in each format:

1. Play music in another app. Open WordPerch, wait for Home, open the Ogg recording's page, then the Opus one's. The music never stops, dips or restarts, and Control Center still shows it.
2. The Ogg page says that the iPhone can't play it. The Opus page has Listen, and Listen plays it and pauses the music.
3. The same with the music on Bluetooth headphones, and with WordPerch opened from closed.

If only some files can't play, the book opens as usual. Its page says how many chapters are affected, for example "2 chapters can't play on this iPhone", and so does the player when it opens. The chapter lists show "Can't play here" in place of those chapters' length. The page works this out from the recording's own files, so lists of books don't carry it.

## Music under an audiobook

The music button and its choices are the ones in Listen. `ReadingMusic` plays under a `ScoredBook`, which is either a text being read or a recording. Music gets quieter while the voice speaks. One notification answers for both: pausing there quiets the music, and playing brings back what was on.

What a reader chooses for a recording belongs to the recording and not to the text of the same book. The [music routes](background-music.md) take the audiobook's ID in place of the book's, and its chapters are named `heard:0`, `heard:1` and so on. The choices are kept in `audiobook_music` and `audiobook_music_on`. If a changed file leaves a recording with fewer chapters, a choice for a chapter it no longer has is ignored.

`python3 tests/integration/flutter_two_sounds.py` plays a generated book and generated music at once in the reader's own audio player and checks that both advance and that stopping one leaves the other playing. It also starts a second file partway in at triple speed. On 25 December 2026 it passed in Chromium 156, WebKit 27.2 on Linux, the Android phone and TV emulators, and the iPhone simulator. It has not run on a real iPhone or a real TV. WebKit on Linux needs GStreamer's base and good plugins on `GST_PLUGIN_SYSTEM_PATH_1_0`.

## On this device

A phone or tablet with the app can keep a recording. The book's menu has "Keep on this device", the same row as for a text. It shows "Saving… 40%" and then "Remove download". A browser can't keep that much sound, and the row says so there.

- Settings → Saved books lists recordings still being saved and paused ones too, for example "Paused, 40%", and counts what they already take up. A tap pauses or goes on. A swipe or a long press removes one, and on a wide screen there is also a Remove button.
- The app says that this device can't play the files before it fetches any of them. It waits up to two seconds for an answer it doesn't have yet. A recording kept earlier, for example before this check existed, says the same in the player, also without the server.
- Over 200 MB, the app says the size before it starts. On mobile data, it waits for Wi-Fi unless the reader says yes for this recording. No recording is kept without being asked for.
- `SoundKeeper` (`apps/flutter/lib/data/offline/sound_keeper.dart`) fetches one file at a time in pieces of 1 MB and writes each piece to the file. After a broken connection or a restart it goes on where the file ends. If the server's file changed in between, that file starts over.
- A recording counts as kept when every file is there. Until then it plays from the server and isn't in the books shown without a connection.
- `KeptShelf` answers for the player. It asks the server first and takes the kept details if none comes within four seconds. A kept file is always played from the device.
- A place is written to the device first and then sent. A place that couldn't be sent is sent when the server answers again, by the rule in [The place](#the-place): if another device is more than 30 seconds further on, that place stays and the player asks.
- If the files changed on the server, the kept copy is fetched again on Wi-Fi. The old one plays until then.
- Files are in the app's own folder, one folder for each recording, and are left out of the phone's backup. Signing out and removing the app's data delete them. Each recording belongs to one reader. Another reader on the same phone doesn't see it.
- On an iPhone, iOS fetches the files, so a download goes on in another app and with the phone locked. See [below](#downloads-on-an-iphone).
- On Android, a download goes on in another app and with the screen off. See [below](#downloads-on-android).

### Downloads on an iPhone

`SoundKeeper` hands each missing file to the phone (`SoundCarrier`) and decides everything else as before. `SoundFetch.swift` runs the background downloads, `SoundShelf.swift` holds the rules, and `SoundBridge.swift` connects both to the app.

- **All files are handed over while the app is open**, up to ten at once, with two connections. iOS delays what an app orders from the background: in a simulator by 90 seconds, then by two minutes, and the delay grows. It also pauses by itself: of two equal runs with ten files, one had nine of them after 75 seconds, and the other stood still for 105 seconds in between. A recording of more than ten files is therefore slower while the phone is locked. Two connections are a request to iOS, not a promise. Over HTTP/2, which a proxy in front of the server may speak, iOS can fetch all ten through one connection.
- **A file counts only if everything fits:** the status, the server's name, its mark (`ETag`) and the exact size. It is moved into the recording's folder at once. "Busy" or an error of the server is tried again after 30 seconds, then after longer, up to 15 minutes. iOS adds a wait of its own if the app isn't open. "Signed out" ends the order and keeps what is there.
- **A half-saved file goes on where it ends**, with its mark. If the rest doesn't fit exactly, the file starts over. iOS's own way to continue is used only for files it fetched from the start, because it could join the wrong pieces otherwise.
- **iOS itself refuses mobile data and personal hotspots.** A yes for one recording moves its files to a second session that may use them.
- **Each file belongs to a reader and a recording.** Signing out, another reader and "Stop" end the downloads. Before a file is stored, the phone checks that this reader is still signed in and still wants the recording.
- The session cookie is in the Keychain for as long as files are ordered, readable after the first unlock and only on this device.
- **Finishing needs no connection.** When every file has its full size, the recording is kept. If the server has a newer version, the next look at it finds that out, and the new files are fetched on Wi-Fi.

If the reader closes the app by swiping it away, iOS ends its downloads. They go on when the app is opened again.

### Downloads on Android

Android freezes an app about a minute after it leaves the screen. While a recording is being fetched, `DownloadWatch` therefore asks for a foreground service of the `dataSync` type (`DownloadService.kt`). `SoundKeeper` still does all the work.

- **The notice** is silent and shows the book's title, how far it is and Pause. Pause keeps what is saved, also after WordPerch is closed. The book's page and menu then offer to go on or to remove it. The notice goes when the last recording is done or paused.
- **While it waits:** nothing is shown while a download waits for Wi-Fi. If the server stays away for five minutes, the service ends. It comes back when the server answers, if WordPerch is open, or else the next time it is opened.
- **Permission:** WordPerch asks to send notifications when the first download starts, once on each device. If the answer is no, the download runs without a notice and Android lists it only among the active apps.
- **Time limit:** Android lets these services run for [six hours in any 24 while the app is in the background](https://developer.android.com/develop/background-work/services/fgs/timeout), all downloads together. Then the service ends and the download counts as paused. Opening WordPerch starts the time anew, and the download goes on from where it was.
- **Google Play** asks for a declaration of each service type in the Play Console. WordPerch isn't published there.

On 26 December 2026 the Android 16 phone emulator saved on over a slow connection for two minutes behind the home screen and for almost three with the screen off. It also did so with notifications refused, and while another recording played. With the limit shortened to a minute, the service ended without an error, Android froze the app, and the download went on when it was opened. Pause took the notice away within a third of a second on that connection, and after a restart the book's menu offered to go on from the same percentage. Deep sleep (Doze) and a real phone are not checked.

## In the reader's own data

- `wordperch.json` has a `recordings` list: for each recording, its place, the music chosen for all of it and for single chapters, the book it belongs to and the `version` of its files. Like for a text, whether music was on isn't in it. The export also has `recordings.csv` with the places in plain words.
- An import looks for a recording with the same `version` in the libraries the reader may open. The version comes from the files themselves, so another server with the same files matches. Otherwise it looks for the same audiobook ID, and then puts back the place and the music for the whole recording, but not for chapters, which may have moved. What is already there stays. A recording that isn't there is named among the missing books.
- Forgetting a book, removing an account and removing a library each delete the places, the receipts and the music that belong to it. If a removed library is added again, its recordings are new, and an earlier export finds them by `version`.

## Code and checks

- [The contract](../../../crates/audiobooks-api), [scanning, grouping and places](../../../crates/audiobooks), [routes](../../../crates/http/src/api/audiobooks.rs) and [the helper's readers](../../../crates/content-helper/src/audiobook.rs).
- `tools/dev/cargo nextest run -p wordperch-audiobooks -p wordperch-content-helper` and `tools/dev/cargo nextest run -p wordperch-http audiobooks`.
- `flutter test test/recorded_book_test.dart test/recorded_place_test.dart test/recorded_music_test.dart test/recording_test.dart test/audiobook_among_books_test.dart test/kept_recording_test.dart test/carried_recording_test.dart test/keep_recording_page_test.dart test/correct_chapters_test.dart test/chapter_correction_test.dart test/heard_follow_test.dart test/download_watch_test.dart test/format_check_test.dart` in `apps/flutter`.
- `python3 tests/integration/series_order.py` puts ordinary tagged files in a folder library of a real server and compares the order on a phone and a TV. It needs `ffmpeg`.
- `python3 tests/integration/audiobooks.py --player` runs the app's player on a real server, as a phone and as a paired TV.
- `python3 tests/integration/flutter_recording_apple.py "WP iPhone" PICTURES`, on the Mac under its lock, plays a recording in the iPhone simulator, locks it and looks for the buttons. It ends in a failure on iOS 26.5, because that simulator shows none: see [the lock screen in a simulator](#the-lock-screen-in-a-simulator).
- `tools/dev/verify-ios-sounds`, on the Mac under its lock, checks the rules of the iPhone's downloads. With a simulator type and runtime, it also runs the real downloader in a disposable simulator against a slow server on that Mac: another app in front, a half-saved file, a busy server, a closed app, a signed-out reader and another reader. A simulator can't be locked and has no mobile data, so those need an iPhone.
- The test files are generated tones: see [the fixtures](../../../tests/fixtures/README.md).

### The lock screen in a simulator

Run on December 27, 2026 with the iPhone 17 Pro simulator of iOS 26.5, on the code of build 296 with the first changes for 297. It used a debug build, a server inside the app and generated tones. The last of its three complete runs gave this:

| Question for [#127](https://github.com/StevenBuglione/wordperch/issues/127) | What the simulator showed |
| --- | --- |
| Does the recording go on when the screen is locked? | Yes, and the music under it too. Both reached 70 seconds through five locks |
| Does the app hand the system what it needs? | Yes. The system's own record has the chapter's name, the speed, and six buttons: play, pause, both in one, 15 seconds back, 30 ahead and a place to move to |
| Do the buttons show on the lock screen? | Not shown. The simulator drew none there, and its Control Centre was empty |
| Does a press reach the book? Does the next chapter's name appear? | Not tried, since there was nothing to press |

A simulator can't answer these at all, so only a real iPhone can: headphone buttons, a call or Siri in between, another app that takes the sound, a phone locked for an hour in a pocket, and what iOS stops to save the battery. The two unanswered questions above belong to the same walk. Until someone has done it, the criterion about the lock screen on phones stays open.
