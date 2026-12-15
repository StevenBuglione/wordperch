# WordPerch design review

This optional Playground mode uses Kotlin and Compose Desktop with the WordPerch kit, fonts and gestures.
It starts before the usual Playground loads its fixture, sessions or local cover directory. There is no
service connection, microphone, speech output or account access. The models, plans, dictation and replies
are examples. The fictional book uses a generated cover, an optional panorama, six study illustrations and six additional fictional jackets in `src/desktopMain/resources`.
Nothing in this module is bundled with a shipping reader.

## Open the preview

On the NixOS workstation, run the following from the checkout root.

```sh
WP_CHAT_PREVIEW=1 tools/dev/playground.sh
```

For a single run without hot reload, use `WP_CHAT_PREVIEW=1 ./gradlew :ui:catalog:playground`
with the desktop toolchain. Omit the environment variable to use the regular Playground.

The opening screen is **Home** on TV. **Change device** keeps the same workspace. The sidebar groups direct entries under **Restart an example**. Scroll to the other groups and Appearance. Choosing a different example replaces the local workspace. Back uses Escape on desktop.

See the [complete review map](REVIEW_MAP.md) for 128 examples, the related issues and the limits of each preview. The [study walkthrough and audit](STUDY_REVIEW.md) explains the proposed sequence. Sample book covers and the illustrated character set live only in the desktop catalog.

## Home and character review

- **Home** keeps navigation above the shelves on TV, tablet and web. Phones have a bottom dock in portrait and compact tabs in landscape. Try Up from the first row on TV, then Up again to reach the tabs. Selecting Home again returns to the top. The **Curated shelves** example starts at the audio rows. The panoramic harbour scene and six square covers are generated fixture artwork.
- **Library → Book explorer** works independently of chat. Try Mara → Relationships → Mother → Read Chapter 2 passage. Return and select Elin’s portrait. The guide separates the evidence from a possible interpretation. The three portraits, timeline, two relationships, two questions per person and three lore entries use a fixed Chapter 7 boundary. The example simulates generated answers and remembers opened questions until restart.
- **Profile** opens at the avatar. Compare Alex → Settings → Admin with Switch profile → Robin → Settings. TV redirects the Admin example to a private companion. These sample roles demonstrate layout and visibility only. They share the same in-memory fixtures. They cannot grant permission, change a real profile or modify a server.
- **Settings → Edit Home** changes the sample season, audio rows and collection visibility. Podcasts extend the proposed design. The example does not fetch feeds or rank real recommendations.
- **Structured document** shows editable blocks and links to characters. Try moving a checklist item and opening its source. **Context & commands** lets you select multiple sources and remove them individually from the composer.

### Decisions to test in review

Keep the main tabs on browse screens. A detail, document, source or biography takes over the frame and has a way back. The TV shows only one relationship at a time with the evidence next to it. Phones stack the same graph above its evidence. Larger families, a changing spoiler boundary, document conflicts with multiple editors and real authorization need separate design and validation.

## Study and conversation

Choose **Story & characters → TV + phone study** to try the handoff.
The phone can check a citation privately or advance the TV. Press Play to advance a recap every
8.5 seconds, or swipe and step at your own pace. Try the character timeline and connections.
In a quiz, choose Explain or Voice and return to your answer. Switch devices midway.

For the voice pairing preview, choose **Chat & voice → Ask about a book**, then **Ask with phone** and **Connect to TV** on the phone that
appears beside it. Both are local views of one in-memory session. Talk, finish the sample question,
open its source, return to the answer, end the call and save the sample privately. Disconnect to
return to the book. Use **Ask with remote** to type independently of the phone. Arrow keys move
focus, Enter selects and Escape returns. The remote can also start a recap or quiz without a phone.

On tablet and wide web, chat stays centered until the reader opens a source or history.
The opening uses a supplied landscape image when available. **Cover artwork only** shows the
fallback using the kit’s ambient backdrop and initials. Paper suppresses the panoramic background. No artwork is
generated at runtime.

**Device** changes the frame while keeping the in-memory conversation, draft and choices.
Selecting a study or conversation scene starts a new example and resets the conversation. Scroll down for Paper and
Reduce motion. Voice keeps a dark background in either theme.

- **Voice** opens mid-answer. Press the status under the ribbon to switch between speaking and listening.
  Try muting, opening the chapter, hiding the transcript in settings, then typing instead.
- **Ask about a book** opens the sample book when you press its cover. In chat, the microphone
  fills in an editable sample sentence. The waveform opens silent voice mode.
- **Explain a passage** opens over the book on a phone. Drag the handle up or use Expand to continue
  in chat. Pull down to dismiss. Larger frames put the explanation beside the page.
- **Conversation** links to a passage. Web can show history, conversation and source at the same time.
  Try saving to Notebook or choosing Quiz me. The TV frame uses arrow keys, Enter and Escape.
- **Draft with a note** lets you edit, remove a source or change the model before sending.
  Open the current model for a shortlist, then All models to search the sample catalog.

## Reproduce the checks

```sh
tools/dev/gradlew :ui:catalog:desktopTest :ui:kit:desktopTest :ui:screens:desktopTest
WP_CHAT_PREVIEW=1 tools/dev/gradlew :ui:catalog:renderParallel
WP_CHAT_PREVIEW=journeys tools/dev/gradlew :ui:catalog:renderParallel
WP_CHAT_PREVIEW=motion tools/dev/gradlew :ui:catalog:render
WP_CHAT_PREVIEW=paired tools/dev/gradlew :ui:catalog:render
WP_CHAT_PREVIEW=study-motion tools/dev/gradlew :ui:catalog:renderParallel -Pshards=1
WP_CHAT_PREVIEW=explorer-motion tools/dev/gradlew :ui:catalog:renderParallel -Pshards=1
```

The journeys pass writes 1,465 captures under `ui/catalog/build/catalog/journeys`. The 90 examples cover eight frames in both appearance modes and 25 companion captures. For a smaller pass add `WP_FLOWS=HOME,WRITE` to the journeys command. It accepts the exact names from `Place` and `Shelf` in `preview/Journey.kt`. Run Gradle invocations sequentially within a checkout. The runner parallelizes rendering internally.

The original conversation and study pass writes 587 stills in `ui/catalog/build/catalog/intelligence`. These include
eight device frames, nine controller views and 36 artwork fallbacks. The motion, paired,
study-motion and explorer-motion passes write silent PNG sequences at 30 fps (240, 360, 600 and 492 frames respectively).
All are Compose Desktop captures. Native keyboards, physical remotes, Wasm, audio, private
account boundaries and real pairing require separate checks.
