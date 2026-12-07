# Wordperch reading assistant

Wordperch lets a reader control the reader by voice, talk about what they have read, and return to the exact word. The gateway and model configured by the reader answer from the book. The standalone reader offers the same conversations and controls through text entry.

## Starting and ending a conversation

- In **Settings → Reading assistant**, set the agent name and opt in to **Wake phrase**. The phrase is “Hey” followed by the name. An optional pronunciation lets the reader use a familiar English spelling for an unusual name. The local detector must be able to pronounce the phrase before wake listening opens the microphone.
- A configured private gateway keeps the assistant name in sync between the standalone and Even apps. Microphone and speech opt-ins remain local to the app that controls the glasses. Renaming clears the old pronunciation.
- Wake listening runs while an EPUB is open on connected G2 glasses. Processing before the wake phrase stays on the phone. A short rolling buffer retains the start of a question spoken immediately after the phrase. The reader sees **Listening** when a conversation is activated. The **Talk to assistant** menu item and R1 hold open the same session on supported Even hosts.
- With GPT voice enabled, audio after activation streams into the existing Codex-backed WebRTC call. The gateway transcribes the captured turn when a live connection is unavailable. Book questions and quizzes use bounded book excerpts and the configured model. Follow-ups stay in the same live call until the reader closes it or the session expires.
- In the answer view, scroll to read the reply and its source. Tap to resume the exact word. “Keep reading” does the same. Cancel, disconnect, or inactivity closes the microphone and ends the live session. Ordinary R1 playback, dictation, and voice search keep their current gestures and take exclusive ownership of the mic when invoked.

## Chapter reviews

At a chapter break, choose **Review chapter** or ask for it by voice. A mid-chapter review covers only the part already read. Wordperch samples the beginning, middle, and recent portions of the available chapter and validates every cited quotation against that text. The review can turn into an oral quiz. The reader can request a different difficulty, answer in their own words, see feedback backed by a quote, and ask another question. The established multiple-choice quiz and provider picker are available alongside this flow.

## Display and failure states

Quick commands display a small listening or working status on the current glasses screen and show the result through the reader’s existing controls. A request to discuss the book, review a chapter, take a quiz, or browse past conversations opens a dedicated view. The reader can scroll through a reply and quote, ask a follow-up, or return to the reading position. Mic, gateway, and model failures leave the position intact.

Even Hub controls WebView execution and microphone delivery when an iPhone is locked. The app releases capture on exit and tries to re-arm an eligible session after reconnect or foreground return. **Speak with GPT Realtime** opens a WebRTC call using the private gateway’s authenticated Codex profile. GPT speaks through the iPhone’s current audio route. Gateway transcription and the app’s validated command handling remain available when the live connection drops. The reader can use **Test GPT voice** to start a conversation and check the headphone route. The glasses microphone stays available for interruptions during a live call. A physical lock-screen test is required for sustained wake listening, AirPods playback, microphone coexistence with 505 WPM, and device battery life.

## Controlling Wordperch

In a voice session, the reader can ask Wordperch to browse, refresh, or search the library, open or download a book, resume a recent book, show the table of contents, change chapters, jump within the book, browse words, adjust reading speed or text size, change playback or chapter pauses, check progress, and open the notebook. A request such as “Open chapter two of Dune at 350 WPM” resolves Dune before navigating or changing speed. If the title is ambiguous, Jeff asks which book to open and resumes the requested sequence when the reader answers. A draft note requires explicit confirmation before writing.

Voice and the R1 share the glasses menu actions. The assistant can describe the current screen, scroll, select a named or numbered item, and return to the previous screen. This works in library folders, contents, notebook lists, quiz settings and quiz answer screens. When the reader starts dictation or voice search through the assistant, the glasses microphone switches to that task. Dictation saves after a pause. The live conversation becomes available again when capture ends.

## Conversation history

The authenticated gateway stores completed turns indefinitely with their time and reading context. The iPhone and glasses read the same history. An interrupted sync retries with the same turn ID. Raw microphone audio stays in the active voice pipeline, separate from the text history. History is available through the conversation button in the phone library or by saying “Show conversation history” on the glasses. “What did we talk about the lighthouse?” searches the saved turns. Say “Older conversations” to page through the results. “Remember that I prefer 350 WPM” records a preference for Jeff to refer to in future conversations. The assistant retrieves related and recent turns in the background. Book excerpts still supply the evidence for chapter answers and quizzes.

## Beta diagnostics

The pilot build enables **Settings → Beta diagnostics** on the device. It reports microphone readiness, wake detection, ring input, command execution, display acknowledgement, Realtime connection and audio timestamps, visibility, and network changes to the reader’s private gateway. The Even host can report whether the Wordperch view is visible. The physical lock state and AirPods route require device confirmation. Events use per-launch identifiers. They carry timing and status fields without book text, transcripts, or recordings. The app resends queued events when it can reach the gateway. The gateway retains up to 20,000 events for up to three days. Other builds default to diagnostics off.

## Live voice transport

When **Speak with GPT Realtime** is enabled, Wordperch establishes an audio and event connection at assistant activation. GPT-Live hears the microphone stream and can speak directly during ordinary conversation. For reader commands, past conversations, exact book questions, reviews, and quizzes, it delegates to Wordperch. The app executes commands using the actual reader, keeps its existing UI visible for quick operations, and sends confirmed results back into the live call. Grounded chapter answers and quizzes still use the selected gateway model. With the Even view in the background, the gateway transcribes the glasses microphone turn. Wordperch executes the request once, then asks GPT Realtime to speak the confirmed result. A short-lived HTTPS media address lets the phone fetch that reply. Wordperch uses a running audio context when available and can also use iOS media playback. The system routes audio to the selected output. A short tone signals that the glasses microphone is listening.

For locked-phone speech, update the Even beta and standalone iPhone reader. With Tailscale connected, open **Settings → Start locked-phone audio** in the standalone reader, then use the glasses as usual. The private gateway delivers the confirmed GPT reply through a background download on the same iPhone. The native player uses the selected audio output. Open **Settings → Stop locked-phone audio** to end the session. After a gateway restart, start the listener again if the session has ended. iOS schedules background transfers, so an AirPods test with the phone locked is needed to verify latency and routing.

## Release checks

1. Verify the WASM detector with 16 kHz fixtures for the default phrase, a changed name, a phrase with an immediate question, and unrelated speech.
2. Verify automatic end-of-speech detection, capture expiration, two consecutive turns, follow-up routing, review and oral quiz, grounded quotes, cancellation, microphone ownership, and exact word resumption.
3. Verify the production build and Even package and run the existing library, reader, notes, and gateway test suites. Check the browser and simulated glasses display.
4. Install the beta on the G2. Test both invocation paths with the iPhone locked for five minutes. At 505 WPM, check playback cadence before activation and the saved position after returning. Disconnect and reconnect while a reply is pending and verify recovery.
5. Publish through the existing private Even Hub beta group.
