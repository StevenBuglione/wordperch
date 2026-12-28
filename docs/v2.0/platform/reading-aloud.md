# Reading aloud through the server

**Part of [#309](https://github.com/StevenBuglione/wordperch/issues/309) and
[#308](https://github.com/StevenBuglione/wordperch/issues/308).** Listen uses the device's own voices unless a reader
picks one of the server's. The server gets its voices from a speech service the owner connects, or from a plugin.
[Bringing your own narration](narration-decisions.md) says why it works this way and what comes next.

On an iPhone or iPad, the list has the installed voices for the system language, the enhanced and premium ones first, without Apple's novelty voices. If a novelty voice was chosen before, Listen reads with the usual voice instead of failing.

A TV can take many seconds to wake its voice. Home and a book's page wake it half a second after they show a book, and make the sound of the sentence the reader is at into a private file. This plays nothing, takes no sound focus, asks no AI, doesn't count as opening the book and isn't done for a book that was never started. The voice is let go, and its files deleted, a few seconds after the reader leaves WordPerch, unless it is still reading. **Listen** plays the prepared sentence at once. If it isn't ready, Listen shows the sentence straight away and says "Getting the voice ready…" after a moment. The music stays as it is and no word is marked until the voice reports its first word. In a prepared sentence, each word is marked when its place in the sound has been played, never when it is only sent to the speaker. The next sentence is prepared while this one plays, so there is no long gap between two sentences. After 45 seconds without a voice, Listen says that it couldn't read aloud.

| | Speech service | Plugin |
| --- | --- | --- |
| Who sets it up | The owner enters an address. No code. | The owner installs a plugin that declares `reading-aloud`. |
| Works with | Any service that offers the OpenAI speech format, at home or online | Anything the plugin can translate |
| Code | [`crates/speech`](../../../crates/speech) | [`plugins/samples/hello-voice`](../../../plugins/samples/hello-voice), and `wordperch-plugin new reading-aloud <name>` |

Both implement the same contract, [`crates/speech-api`](../../../crates/speech-api), so the server and the apps treat
them alike.

## Connecting a speech service

**Admin → AI and X-Ray → Reading aloud** asks for an address, and optionally a key, a model, a list of voices and a
certificate authority for a home service with its own certificate. WordPerch asks the service for its voices before
saving, so a wrong address or key is refused at once.

- WordPerch sends `POST v1/audio/speech` and plays the MP3 as it arrives. It lists voices with `GET v1/audio/voices`. A
  service without that list needs the voices' names.
- `http://` is accepted only for an address on the owner's own network.
- The key is sealed in the server's database and never shown again. Changing the address needs the key again, so a new
  address can't be sent a key meant for the old one.

## Voices on the device

Listen, Focus and the voice samples read with a voice that speaks on the device. What follows is only about voices that belong to the device or its browser. The server's voices have [their own agreement](#what-a-reader-agrees-to).

| Where | What WordPerch does |
| --- | --- |
| Browser | A browser can offer voices that are made online by its maker, and may even prefer one. WordPerch picks a voice the browser marks as its own (`localService`). If there is none, or the reader picks one marked **Online** in the list, it asks once: "This voice is made by your browser's maker. The text you listen to is sent there." |
| iPhone and iPad | The system's voices speak on the device. |
| Android and TV | Voices that need a connection aren't listed. If the system's usual voice is one, or it has none for the device's language, an installed voice reads instead: first in that language, then in English. If nothing is installed, the voice engine isn't asked at all, and Listen says that the device couldn't read aloud. It says the same if the engine shows no sign of starting for six seconds, or hangs while it is asked for its voices. The next Play tries again. |

- A yes is kept in that browser for that reader. **Not now** sends nothing, and the question comes back the next time it is needed. If the browser has a voice of its own, that one reads. If it has only online ones, Listen says in one line why it is silent. A [voice from the server](#connecting-a-speech-service) reads there too.
- Focus never goes silent without a word. After **Not now**, or when a voice fails, it shows the same line once as a small message, which a screen reader speaks. Its voice is then off, and the words go on at the reader's pace.
- A private book is never read by an online voice, whatever was agreed before. Another voice on the device reads it, or Listen says that this browser has no voice of its own. If WordPerch can't find out whether a book is private, it counts as private.
- A browser says itself which voices are its own. WordPerch can't check that.
- Dictation in a browser asks once in the same way before the microphone opens: "Your browser's maker turns your words into text. What you say is sent there."

`lib/speech/online.dart` holds the rule and `WebSpeaker` refuses an online voice unless it gets a yes, so a new caller is covered without doing anything. `test/online_voice_test.dart`, `test/focus_silent_test.dart` and `test/browser/online_voice_test.dart` check it with made-up voices. On Android, `VoiceChoice` picks the voice and `SpeechWatch` gives up on an engine that hangs. `VoiceChoiceTest.java` and `VoicePulseTest.java` check the rules. No service is used.

## What a reader agrees to

- Nothing is sent until the reader agrees, once for each speaker. They see where the text goes, what is kept and who
  pays. If the owner points a speaker at another address, the reader is asked again.
- **Private books are never sent.**
- The app sends a place in the book, never text. The server cuts the passage from its own copy, at most 4,000
  characters, and only for a book that reader can open.
- Deleting a reader deletes their choices.

## What the plugin can and can't do

- It reaches only the address the owner entered, through the host. A redirect to another host or port isn't followed,
  and other addresses on the same network are refused.
- The host adds the key to each request. The plugin is never given it.
- Audio is streamed in parts, with limits on size, time and memory. Closing the reader or choosing another passage
  cancels the request.
- A failure is one of seven kinds, such as a refused key or no credit left. Listen then carries on with the device's own
  voice and says so.

## When each word is spoken

A service that makes a voice often knows when it says each word. A plugin can pass that on (plugin API 2.9), so the app
can mark the word being read instead of the sentence.

- **For a plugin:** return `true` from `Reading::tells_words` and the words from `Reading::words`, and export with
  `export!(MyPlugin, word_times)`. `WordPlaces` finds a service's words in the text. plugin.json needs no entry, and
  `apiMinor` can stay as it is: an older server loads the plugin and never asks for the times. `hello-voice` shows it
  with a made-up service path, `v1/audio/speech/timed`.
- **The server checks every word** and leaves out one it can't rely on. A word must be a whole word inside the text, come
  after the one before it and end before the sound does. The server measures the sound itself, for MP3, WAV, Ogg and AAC.
  It can't measure FLAC, so a reading in FLAC has no word times. A plugin that sends wrong times gets a warning in the log,
  with a count and never the text.
- **Times arrive with the audio.** A word is sent just before the part of the audio that completes it, never ahead of it.
- **No word times** come from the owner's own speech service, because `v1/audio/speech` has no place for them, nor from
  the device's voices through this route, nor from a plugin built for an older API.

`POST /api/v2/me/speech/{speaker}/readings/timed` takes the same passage as `/readings` and works for every speaker. A
paired TV has it under `/api/v2/display`. It answers `multipart/mixed`, and each part has its length:

1. JSON, once: `{"audio": "audio/mpeg", "wordTimes": true}`. With `false`, mark the sentence.
2. JSON, when words are known: `{"words": [{"start": 11, "end": 15, "fromMs": 0, "toMs": 240}]}`. `start` and `end` are
   places in the section's text, counted as in the passage. Times count from the start of this reading.
3. Audio, as it is made. Joined together, the audio parts are the file `/readings` sends.

A reading that stops early has no closing boundary. A word can be missing, so keep the sentence marked until the next word
comes. `wordTimes` in the list of speakers says whether to expect any. Listen asks for the times and reads without them from an older server.

## What was sent

Before a passage goes to a speech service or a plugin with a destination, the server writes it down. If it can't, it
sends nothing. The reader finds it under **Settings → AI activity → Requests and costs**, among the AI requests. Someone
who may not use AI finds the same list under **Settings → AI & voice**. A paired TV shows none, but what it plays is in
its reader's list.

- **One entry for each stretch of listening:** the same reader, book, voice service and address, with no pause longer
  than 30 minutes. It has the book, the service's name and address, when it began and ended, the number of characters and
  who pays. It never has the text, the chapter or the voice.
- **Everything sent counts,** also a passage the service then refused, one that was sent twice and one fetched ahead but
  not played. A passage WordPerch refuses, because the reader hasn't agreed or the book is private, isn't sent and has no
  entry.
- **The price is unknown** when the owner or the reader pays, because no speech service reports it with the audio.
- **It isn't an AI request.** It doesn't count toward a reader's daily or monthly limit, nor in the owner's totals.
- **Kept for 30 days,** the newest 20 in the list and all of them in the reader's [export](../../../crates/reading/src/export/intelligence.rs).
  Clearing the AI history, forgetting the book and deleting the reader remove them.
- **A plugin that names no destination** makes the voice on this server. Nothing leaves, so there is no entry.

The rows are in `speech_receipt` ([`receipts.rs`](../../../crates/speech/src/receipts.rs)), and `GET /api/v2/me/intelligence/usage`
lists them with the task `read_aloud`.

## Verification

- `reading_aloud_contract!` in the SDK runs on every plugin. `crates/speech/tests/contract.rs` runs the server's version.
- `speech_times_contract!` runs the sample as a real plugin and shows that times arrive before the service has finished, and
  that a word past the end of the sound is left out. The sample built for API 2.2 still reads, without word times.
- The conformance suite connects a stand-in service, checks consent, private books and each refusal, and plays a passage.
  It compares the characters in the receipt with what the stand-in received.
- `speech_receipts_contract!` checks what makes one entry, that entries are each reader's own, and the 30 days.
- `apps/flutter/test/server_speech_test.dart` covers the owner's form, the voice list, playback and the fallback.

**Not verified:** a real speech service, and playback on a real iPhone, Android phone or TV. The Android bridge compiles.
The iPhone bridge hasn't been built.
