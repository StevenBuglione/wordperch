# Debugging runbook

> V1 reference for migration. For the current Compose apps and web checks, see [WordPerch 2.0](README.md#wordperch-20).

## Start with the failure on screen

1. Capture the actual failing surface while it is visible. Preserve the screen and user progress before pressing Back, restarting or installing another build.
2. Record build version, surface and transport, UTC timestamp or timezone, exact command or interaction, foreground or locked state, selected audio route, network state and what succeeded just before the failure. For book-specific issues include the edition and chapter only in the private troubleshooting context.
3. Correlate the client and gateway by time and diagnostic run ID. Use a fixture or disposable data to reproduce whenever possible. Record the result that reaches each boundary so a failed workaround does not obscure the original behavior.
4. Verify the same action after the change and check an adjacent behavior. For example, fixing Search's IME should retain typed spaces, result focus on Back, and the same cover sizes in Browse and results.

Do not erase app data, overwrite an active vault, unpair the reader's devices, or restart services as a first diagnostic step. Downloads, pending recordings, bookmarks and active debug evidence may be local to the affected surface.

## Capture points

| Surface | Useful evidence |
| --- | --- |
| Browser/PWA | DevTools Console and Network, original page origin, service worker and hashed assets, IndexedDB and local storage. Use a fresh profile to compare while preserving the failing data. |
| Standalone iPhone | Xcode run/device console, installed bundle and version, lock state, current audio route, app visibility, and native receiver progress. Use `xcrun devicectl list devices` and `xcrun devicectl device info apps --device "$IOS_DEVICE"`. Inspect supported CoreDevice actions with local help for your installed Xcode version. |
| Official Even | Installed private beta version, G2 frame, ring gesture, `app.visibility`, `glasses.*`, `ring.*`, `mic.*`, `display.*`, `assistant.*` and Realtime events. The Even simulator helps reproduce rendering; a visible frame through the lenses and actual audio output need the device. |
| Perch Gateway | **Session activity**, local `Documents/bluetooth-session.log`, Swift runtime and G2/R1 pairing state, `display.pace`, phone lock state. See the [Perch debug instructions](../../ios/Gateway/README.md). |
| Android TV | `adb` screen capture and package state, WebView route, active focus and DOM, input-method visibility, gateway display response and actual TV pixel output. |
| Gateway | Configured service output, scoped API probes and `/diagnostics`. Read-only inspection of a copied SQLite DB or NAS snapshot for durable results. Avoid echoing the full service environment or private config. |

```sh
adb devices -l
adb -s "$TV_SERIAL" exec-out screencap -p > wordperch-tv.png
adb -s "$TV_SERIAL" shell dumpsys activity activities
adb -s "$TV_SERIAL" shell dumpsys package com.wordperch.tv
adb -s "$TV_SERIAL" shell dumpsys input_method
adb -s "$TV_SERIAL" logcat -d -t 300
```

For a debug WebView, inspect it via Chrome DevTools. [BrowseWeb.kt](../../android-tv/app/src/main/java/com/wordperch/tv/BrowseWeb.kt) uses an app-local WebView. The production page is `shell.html`; the separate Android design activity loads the review. These two views answer different questions. Capture real Android input with D-pad navigation rather than relying solely on a browser click. For a focus bug note the route, current element's `data-focus`, result scope and expected Back target.

### Beta diagnostics

Enable **Settings → Beta diagnostics** on the client being tested. Pilot packaging can opt in by default. The service filters accepted fields and keeps a bounded timeline up to three days. The app can batch up to 35 events per send and retry from local storage. Use a limited read and record whether events are recent for the expected build. Absence can indicate a disabled client, offline queue, wrong destination or app suspension.

```sh
curl -fsS "$WORDPERCH_GATEWAY/health"
curl -fsS "$WORDPERCH_GATEWAY/diagnostics?limit=60" |
  jq -r '.events[] | [.at, .version, .event, (.data.status // ""), (.data.duration // "")] | @tsv'
```

These examples assume an authorized tailnet client with trusted HTTPS. Use the gateway's configured authentication and trust root for other installations. Avoid printing bearer credentials, transcripts or book text. Diagnostics [client](../../src/diagnostics.ts) and [server](../../server/diagnostics.py) specify the exact event schema and scope. The pilot traces report status and numeric timings. Conversation history and notebook text live in separate stores.

## Library, transfer and reading position

| Symptom | Isolate and verify |
| --- | --- |
| Health fails on the server | Check listener/service, config path, port and file ownership. `FLOWREAD_OPDS` is required at startup. Inspect the journal for the deployed instance rather than starting a second service with the same database. |
| Loopback works, phone/TV cannot resolve or trust HTTPS | Check actual hostname, tailnet connection on that device, split DNS or Serve status and trust chain. If Safari works after trust but Even fails, also inspect the installed manifest's exact whitelist and the WebView Origin. |
| Health works, library gives 401/403 | Check bearer vs authenticated proxy path, exact owner identity and CORS. Optional origin logging records rejected origin metadata. Keep loopback authorization and HTTPS/Origin policy intact. |
| Browse lists too few books | Compare `/library` count and title results with the actual OPDS feed and pagination. Then compare cached scope and filters. Determine whether the item is in the upstream catalog, gateway response, downloaded list or display only. |
| Two entries for one title or stale cover | Compare library source, remote ID, edition hash, parsed text identity and cover revision. Same-title editions can be legitimate. Check imported versus downloaded copies and change covers without clearing unrelated libraries. |
| Download stops or remains at opening | Record the stage and bytes. Check range or full body response, saved fingerprint, EPUB parse duration, pending storage entry and display publication. Retry with the same title once unlocked and once on the supported locked path. Open offline after the download and verify the exact word. |
| Resume moved or Kindle seems behind | Identify native page, headset checkpoint, local book record, gateway exact progress and Kavita's coarse position. Verify the edition and timestamp in all records. Live mirror activity is transient. Check whether an existing newer bookmark won a 409. |
| Widget appears stale | Compare current opened edition, `/widget` source, widget manifest endpoint, and expanded recents. Check the host refresh cadence. Test a switch to a book without art and an offline-to-online update. |

## Glasses display, cadence and input

1. Record transport, firmware, WPM, chosen size/system choice, book, start state, phone lock state and the exact ring action. Confirm whether the paused frame, stock-font playback, bitmap playback and return-to-pause each work. At 400 WPM the interval is 150 ms; higher speeds have less time per word.
2. Check screenshot through the lens and `display.pace` or `display.pace-error` on the target build. Distinguish requested speed, recent accepted WPM, send gap p95, bridge duration, image composition/encoding, Bluetooth write and firmware acknowledgment. Perch's styled path has image ACK evidence; SDK acceptance and text writes are weaker than observed pixels.
3. If the first frames arrive then freeze on lock, compare unlocked, lock-while-playing and start-from-lock runs. Verify background/screen state and GATT queue progress. Avoid generalizing from Even to direct Perch or from one short burst to sustained playback.
4. For R1 toggles and scrolling, verify normalized events, duplicate handling, command path and actual final scene. Compare paused and playing features separately. In Read in Context check paragraph clipping, live scrolling when the assistant was used, and the active position after resuming.
5. For a blank direct G2, inspect connection milestones, firmware-ready state, frame type and ACK. If Tally works while Wordperch is blank, follow the module, bridged frame and native renderer path before reconsidering pairing.

## Agent, voice, quiz and notes

| What failed | Check in order |
| --- | --- |
| Wake phrase or cue | Installed version, name/pronunciation saved on that app, wake opt-in, book open, G2 microphone permissions, local detector readiness, first PCM frame, capture timeout. Try the explicit **Talk to assistant** route to separate activation from capture. |
| Cue plays but Jeff stays silent | Verify capture → transcription → routed action/evidence → reply authorization → player start → audio completion. Realtime connection or a transcript can be present while the route is silent. Confirm AirPods are the actual output device. |
| Audible but slow | Measure end-of-speech, transcript, tool/provider response, first stream/media, player start and audible first reply separately. Distinguish reused voice session from cold start. Compare unlocked and locked runs using the same short utterance. |
| Wrong book/chapter or repeated clarification | Capture current book IDs and screen/edition context. Test an unambiguous request and an ambiguous edition. Check `read_chapter` scope and source, then confirm that the user sees the same position afterward. A named Chapter 3 from Dune Chapter 4 must use the intended Dune Chapter 3 evidence. |
| Claim or quiz evidence looks wrong | Check exactly what text and offsets were passed, whether the provider honored the requested task and whether the quote resolved in range. A verified substring alone does not establish a kinship or motive. Check quiz batching and long answer paging. |
| Draft disappeared or a note filed twice | Distinguish drafted, locally queued, saving, gateway committed, and acknowledged on TV. Compare note ID, operation ID, draft version, canonical current revision, and source anchor. Confirm whether a later edit prevents Undo. |
| Obsidian edit did not return | Check whether the note is legacy Markdown or a structured ZIP export. For legacy, confirm the watched vault root, file identity metadata, concurrent mobile edits, and next sync. Structured inbound edits are unfinished. |

## TV and cross-device sessions

- A request from G2 may reach the gateway while the TV is asleep, disconnected, on another route or reporting an older scene. Check the TV's own HTTPS connection and `/tv/display` poll. Jeff Live currently expects a single recently seen display. Close spare test instances for the acceptance run.
- A recap's words are separate from highlights and the reader checkpoint. Match the scene and step reported back by the TV, then look at audio start, complete, interruption or timeout. A result cached on the gateway does not prove the display or speaker applied it.
- For book-art and episode failures, verify the prepared edition path, fetched edition fingerprint, current spoiler cutoff and the actual media result. Confirm if the screen is production or the sample review before diagnosing missing real data.
- For a software keyboard covering results, inspect `dumpsys input_method`; the expected Android Search path uses Wordperch's remote keyboard. Check that a physical keyboard can still enter spaces. Verify Browse and results cover dimensions and focus after leaving a source or note.
- For loss of view during an image request, distinguish preflight, generation, ready board and the user's decision to open it. Track model timing separately from TV pending-state update. Check reconnect and selection before claiming exact one-job recovery across restarts.

Escalate with the blocking boundary, expected/observed behavior, artifact and minimal reproducible steps. Report uncertainty where only a simulator, a synthetic gateway stimulus or the user's description establishes one part of the behavior.
