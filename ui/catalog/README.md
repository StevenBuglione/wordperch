# Intelligence design review

This optional Playground mode uses Kotlin and Compose Desktop with the WordPerch kit, fonts and gestures.
It starts before the usual Playground loads its fixture, sessions or local cover directory. There is no
service connection, microphone, speech output or account access. The models, plans, dictation and replies
are examples. The fictional book uses a generated cover in `src/desktopMain/resources/river-gate.jpg`.
Nothing in this module is bundled with a shipping reader.

## Open the preview

On the NixOS workstation, run the following from the checkout root.

```sh
WP_CHAT_PREVIEW=1 tools/dev/playground.sh
```

For a single run without hot reload, use `WP_CHAT_PREVIEW=1 ./gradlew :ui:catalog:playground`
with the desktop toolchain. Omit the environment variable to use the regular Playground.

**Device** changes the frame while keeping the in-memory conversation, draft and choices.
**Jump to a scene** starts a new example and resets the conversation. Scroll down for Paper and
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
WP_CHAT_PREVIEW=motion tools/dev/gradlew :ui:catalog:render
```

The output in `ui/catalog/build/catalog/intelligence` includes 208 stills across eight frame sizes
and 14 scenes. The motion command renders 240 silent frames at 30 fps. These are Compose Desktop
captures. Native keyboards, physical remotes, Wasm, audio and model behavior require their own checks.
