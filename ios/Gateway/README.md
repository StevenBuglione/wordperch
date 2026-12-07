# Perch Gateway

Perch Gateway is a private SwiftUI iPhone host for glasses apps. Its bundle ID is `com.sbuglione.wordperch.gateway`. Wordperch uses its existing packaged reader, EPUB storage and native audio plug-in. Tally is a SwiftUI app that persists its count on the iPhone. An app registers a phone view, enter and leave callbacks, and a gesture handler in `GatewayRuntime.apps`. The active module owns the glasses view.

## Direct Bluetooth on iPhone

Perch Gateway uses the Mentra Bluetooth SDK 3.4.1. Open **Direct Bluetooth** and choose **Find G2 glasses**. Once the G2 is ready, choose **Find R1 ring**. A tap in Tally increments the count. Double-tap in Tally to return to the launcher. Wordperch sends the same layout and cover artwork to both transports. Perch’s direct Bluetooth path uses Mentra’s positioned text and bitmap containers. R1 double-tap goes back in Wordperch. Use **Quick actions → Perch apps** to return to the launcher.

If the G2 times out while iOS is asking to pair, finish accepting the Bluetooth prompts and choose **Reconnect saved G2**. If the R1 scan is empty, use **My Devices → R1 → Connection → Disconnect** in Even Realities before retrying in Perch. The Disconnect action keeps the Even account binding.

**Session activity** shows the current attempt. The last 100 Bluetooth milestones are also saved locally in `Documents/bluetooth-session.log` and can be read from a paired development Mac with `xcrun devicectl device copy from` and the `appDataContainer` domain for `com.sbuglione.wordperch.gateway`. This trace stores pairing stages and error codes.

When private diagnostics are enabled, `GET /wordperch/diagnostics` contains `display.pace` and `display.pace-error` events with the requested and delivered pace, font mode, image size, browser composition, native encoding, CoreBluetooth submission, and firmware acknowledgment timing. Only styled words have firmware image acknowledgments. The trace contains numeric measurements and mode names. Confirm the iPhone lock state with `xcrun devicectl device info lockState` and verify the visible word through the G2 lenses.

For a locked-phone audio check, select AirPods and connect Tailscale, open Tally, and lock the phone for five minutes. Hold the R1, say a short phrase and tap to send. The gateway accepts microphone samples from the G2, sends the clip to the private Wordperch transcription endpoint and plays a spoken echo through the current iOS audio route. Session activity records whether samples arrived and playback advanced. To check the reader, enable spoken replies in Wordperch and repeat with a reading command. The reader still runs in a WebView, so test it separately from Tally.

## Run

From the repository root, run `VITE_WORDPERCH_SHARED_GATEWAY=https://library.wordperch.internal/wordperch npm run build:ios`. Run `ios/Gateway/SDK/prepare-mentra.sh` to check out the pinned Mentra package and expose its G2 scene renderer. Open `ios/Gateway/PerchGate.xcodeproj`, select the PerchGate scheme, choose your signing team and run on iPhone.

For the optional Even Hub connection, the companion uses the Even Hub SDK for display and ring input. Both sides use the owner's authenticated Wordperch HTTPS gateway. Deploy `server/perch_link.py` alongside `server/flowread.py`. Build the companion with `npx vite build --config ios/Gateway/Companion/vite.config.ts` and package it with `npx evenhub pack ios/Gateway/Companion/app.json build/perch-gateway/companion -o build/perch-gateway/PerchGateway.ehpk --sdk-ver 0.0.16`.

Start a companion session in the native app, then open the companion in Even. Swipe on the launcher to choose an app and tap to open it. Choose **Gateway apps** from the glasses context menu to return. In Tally, a tap increments and an upward swipe decrements. The companion connection screen on the iPhone shows display acceptance and the last input. Hardware rendering, background execution, and audio output require separate on-device checks.

## Transport

The relay holds one host and one companion per personal gateway. Display revisions and input sequence numbers prevent delayed frames and retried taps from changing another module. It holds only current session data in memory. The companion only acknowledges frames after its Even SDK display calls succeed. The relay runs only when the user selects the Even Hub companion. Direct Bluetooth uses the native SDK for display, gestures and microphone samples. The push-to-talk path transcribes a finished clip before answering.

Run `python3 -m unittest discover -s server` from the repository root. The PerchGate scheme includes an iPhone simulator UI test for app switching, tally persistence, and loading the bundled reader. The separate two-simulator test uses a loopback relay and simulated ring input.


### Context menu and scroll checks

Run `npm test` to check the direct host menu payload, command dispatch and scroll batching.
For a visual smoke test, start the Vite server with `npm run dev` and launch the Even Hub Simulator with `--automation-port 5415` pointed at `/simulator/glasses/perch-menu.html` on that server.
Run `python3 simulator/glasses/check-perch-menu.py` with ImageMagick and Tesseract available. It checks the menu before and after navigating to the Library, scrolls to Downloaded, returns to the book, and opens the menu during playback. The screenshots go to `build/perch-menu`.

The fixture runs Perch’s web display and input adapter with sample books. The simulator renders its output through Even Hub. Perch’s Bluetooth packets, firmware responses and latency are verified on the G2 using **Session activity**.

## Jeff's private reader tools

Deploy `server/reader_tools.py` alongside `server/flowread.py`. The existing gateway origin and identity checks apply to `POST /wordperch/assistant/mcp`. Use JSON-RPC 2.0 and MCP protocol version `2025-11-25`. An authenticated client can inspect the tool catalog with `tools/list`. Calls require an active reader turn, whose short-lived capability is passed as `X-Wordperch-Turn`. Keep that token inside the trusted gateway and reader. The phone receives each call over the active turn and returns the state it applied. G2 display acknowledgments and audible replies are tracked separately.

Wordperch routes recognized book/chapter/speed commands directly through these tools. Other requests use the configured Codex profile, with returned phone state informing each tool decision. The existing GPT audio path speaks the result.

After an R1-started reply finishes, Jeff listens for a follow-up for up to eight seconds. The reader keeps the same conversation for up to three hands-free turns. In Read in Context, swipes keep moving through the passage and Jeff's status appears at the bottom. Other ring controls can end an idle follow-up. The app holds a short lead-in locally and starts sending microphone samples only when it detects speech.
