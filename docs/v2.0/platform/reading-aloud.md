# Reading aloud through the server

**Part of [#309](https://github.com/StevenBuglione/wordperch/issues/309) and
[#308](https://github.com/StevenBuglione/wordperch/issues/308).** Listen uses the device's own voices unless a reader
picks one of the server's. The server gets its voices from a speech service the owner connects, or from a plugin.

On an iPhone or iPad, the list has the installed voices for the system language, the enhanced and premium ones first, without Apple's novelty voices. If a novelty voice was chosen before, Listen reads with the usual voice instead of failing.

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

## Verification

- `reading_aloud_contract!` in the SDK runs on every plugin. `crates/speech/tests/contract.rs` runs the server's version.
- The conformance suite connects a stand-in service, checks consent, private books and each refusal, and plays a passage.
- `apps/flutter/test/server_speech_test.dart` covers the owner's form, the voice list, playback and the fallback.

**Not verified:** a real speech service, and playback on a real iPhone, Android phone or TV. The Android bridge compiles.
The iPhone bridge hasn't been built.
