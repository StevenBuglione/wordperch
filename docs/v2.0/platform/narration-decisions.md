# Bringing your own narration

Decision record for [#104](https://github.com/StevenBuglione/wordperch/issues/104), December 27, 2026. [Reading aloud
through the server](reading-aloud.md) describes what is built. This record says why it is built that way, what comes
next and what WordPerch won't do.

## One contract

`Speaker` in [`crates/speech-api`](../../../crates/speech-api) covers every service that turns text into sound: a cloud
service, an engine on the owner's own network and a plugin. WordPerch asks for a passage of at most 4,000 characters, in
a voice and at a speed. The contract has a place for the language too, which the server leaves empty today. It gets sound in a common format, as it is made, and the time of each word if the
service knows it.

Audiobooks are not narration. A finished recording is a book in the library, with its own place, chapters and narrator
([audiobooks](audiobooks.md)).

| Alternative | Why not |
| --- | --- |
| A contract for each kind of service | The app would show the same choice in several ways, and each kind would need its own consent, limits and fallback. |
| Whole chapters in one request | The first sound would come late, a changed speed would throw away a chapter, and a stopped reading would already be paid for. |
| An engine inside WordPerch | It would need a model and a lot of computing power on the owner's server. A service on the same network does that without WordPerch shipping one. |

## The device's own voice

It stays the usual voice and the fallback, and it stays in the app. It is not a server speaker, because its sound never
passes through the server and it works without one. When a service fails, Listen carries on with the device's voice and
says so.

## Which word is being read

1. If the service or plugin tells when each word is spoken, the server checks the times and the app follows them.
2. If not, the app works out the word from how much of the sentence has been played. The sentence it marks is exact, and
   the word is a guess.

WordPerch doesn't line up sound and text itself. That needs a speech model and more time than a sentence leaves. A
plugin may do it and send the times.

## How far ahead

Listen fetches the sentence it reads and the next two. A stopped reading wastes at most those, and a short break in the
connection isn't heard. A paused reading goes on at the word it had reached, and the rest of that sentence is asked for
again. A TV and a phone do the same.

## When the app is in the background

- **iPhone, iPad, Android phones and tablets:** Listen goes on when the screen locks or another app opens. The lock
  screen shows the chapter and has the controls. It is the same player for the device's voice and for a service, and the two sentences fetched ahead
  cover the gap while the next one loads.
- **TV:** Listen pauses and keeps its place.
- **Browser:** WordPerch doesn't pause when the tab is hidden. Whether the sound goes on is up to the browser and the
  device.

| Alternative | Why not |
| --- | --- |
| Pause everywhere | People listen with the phone in a pocket. |
| Fetch the whole chapter before the screen locks | It would send and pay for text the reader may never hear. |

Android asks for a playback service with its own notification. Listen shares it with recorded audiobooks and music:
[what Listen plays](../../contributing/flutter-architecture.md#listen-outside-the-app) has the rules.

`apps/flutter/test/now_playing_test.dart` checks the iPhone's rule and `apps/flutter/test/aloud_outside_test.dart`
Android's, with a stand-in for the device's voice. A service's voice on a locked iPhone and a hidden browser tab haven't
been tried.

## Keeping the sound

The server keeps no sound. Sound may be personal to the reader, some services forbid keeping it, and one book takes
hundreds of megabytes. The app keeps only the sentences it is about to play.

Later, a device may keep what it has already played, so hearing a page again costs nothing:

- It is kept by speaker, address, voice, speed, edition and place in the text. If any of them changes, it isn't used.
- It has a fixed limit, and what was heard longest ago goes first.
- It goes when the reader withdraws their consent, makes the book private, removes the book from the device or signs out.
- A plugin can say that its sound may not be kept.

Reading aloud without a connection uses the device's voice. Making a whole book in advance isn't planned: it would send
and pay for text the reader may never hear.

## What it costs

WordPerch knows how many characters it sends. It doesn't know a service's prices, which change and differ by account.

- Before the first reading of a book that somebody pays for, the app says how long the rest of the chapter and of the
  book is, in characters, and who pays.
- A plugin may give its price for a million characters. Then the app adds an estimate, named as one.
- WordPerch sets no spending limit of its own. The limit belongs to the account at the service, where it can't be passed
  by another app. When the credit is used up, Listen says so and carries on with the device's voice.
- Each stretch of listening leaves one receipt with the speaker, the address, the book and the number of characters,
  never the text. It is [listed with the AI requests](reading-aloud.md#what-was-sent).

## Permission

The [core boundary record](core-boundary.md) names `text:narrate` as a permission of its own, because narration sends
whole chapters. In the plugin kit that permission is the kind `reading-aloud`: a plugin can't get text to read without
it, and it gives no access to anything else. The reader then agrees once for each speaker and address. Private books are
never sent.

## Services whose terms may not allow it

- WordPerch doesn't ship, list or recommend a plugin that breaks a service's terms.
- It doesn't stop the owner from installing one either. The owner turns on custom plugins, and WordPerch marks the
  plugin as not reviewed.
- The plugin says where text goes, what is kept and who pays. WordPerch shows those words as the plugin's own. It makes
  sure of the address only, because it opens every connection itself.
- Whether an account may be used this way is between the owner and the service.

## The first deliverable

**A reader sees what a paid voice will read, and can look up later what was sent.**

The open points are tracked in [#446](https://github.com/StevenBuglione/wordperch/issues/446).

- [ ] Before the first paid reading of a book, the app shows the characters left in the chapter and the book, and who
      pays. A voice nobody pays for shows nothing.
- [ ] A plugin's price turns into an estimate. Without a price, no amount is shown.
- [x] Every reading that leaves the server has one receipt for each stretch of listening, with the speaker, the address,
      the book and the number of characters. It holds no text.
- [x] Forgetting a book and deleting a reader delete those receipts.
- [x] A passage WordPerch refuses isn't counted. One that was sent counts, also if the service then refused it or the
      reader stopped listening: the text has left the server.

To verify it:

1. Server tests with a stand-in service count the characters that arrived there and compare them with the receipt, also
   after a refusal and a stop.
2. App tests show the notice for a voice the owner pays for, one the reader pays for and one nobody pays for.
3. The conformance suite reads a passage and finds its receipt.
4. A real service is tried once with the owner's approval. It isn't needed to build the deliverable.

It waits for no other issue. The contract, consent and fallback are there, and the plugin kit can add a price to
`plugin.json` as an optional entry. Keeping sound on the device is a second deliverable and needs the first one's notice
to say what is saved.
