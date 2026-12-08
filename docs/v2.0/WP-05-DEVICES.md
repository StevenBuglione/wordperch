# WP-05 private display pairing

Open the server reader URL with `?display=1` on the display and choose **Start pairing**. On another screen, sign in as a reader on the same server, choose **Pair a display**, enter the displayed eight-character code, review the device name, and approve. The display exchanges its private proof for an HttpOnly cookie. The reader can revoke their device from the same menu. The display can disconnect itself.

The exchange follows the split proof and human code pattern in the OAuth device authorization grant. WordPerch uses a same-origin cookie and its own pairing API. It does not operate an OAuth authorization server. Pairings expire after ten minutes. The API rate limits guesses and bounds outstanding requests. The cookie expires after 30 days or is revoked earlier. The credential authorizes display status and explicitly attached reading sessions. A paired display can retrieve the active section and submit writer commands during its lease. The credential has no catalog, original EPUB or general progress access. [RFC 8628](https://www.rfc-editor.org/rfc/rfc8628.html)

Run `./ops/verify kavita-contract --wordperch --same-origin-replacement` after building server Web and JVM. Independent Chromium contexts for the display and two readers verified remote approval, display reconnect after reload, reader isolation and revocation. API checks verified denied owner-only credentials, pending and invalid proof, one successful exchange, replay denial and sign-out. Source replacement revokes prior-generation devices and approvals.

## Android TV and a scoped reading position

On Android TV, open **Settings**, enter the server base address and choose **Pair with WordPerch 2.0**. The Android entry uses the same server page as the browser display, requires HTTPS in release builds and keeps its web content on the selected origin. From an open book on the web, choose **Show current word on TV** and select your paired display. The server verifies current book access before publishing and on each display poll. The position expires after fifteen minutes and disappears when the sender signs out, upstream access is lost, or the display is revoked. The TV receives only the title and the word at the selected text offset.

The stock Kavita contract verified that an approved display starts empty, renders the selected word, and clears it after revocation. A debug APK on the Android TV 36 emulator connected to the same disposable server through adb reverse, used D-pad Center to start pairing, showed the exact word with a bold focus letter from its synthetic EPUB and cleared it after revocation. Physical devices and release HTTPS remain open. [Android WebView reference](https://developer.android.com/develop/ui/views/layout/webapps/webview)

Browser senders can update the chosen TV position while a 30-second writer lease is active. Each accepted update advances a durable revision. The server declines stale revisions, changed replay payloads, expired writers and updates after revocation. The JVM fixture reopened SQLite and recovered the exact rendered offset and command receipt.


## Continuous reading and handoff

Open a book on the web, choose **Show current word on TV**, then **Read together on WordPerch TV**. Both screens render the current section with the same tokenizer and WPM. **Hand off to TV** or **Hand off to web** pauses at the current word and saves the bookmark. **Take control** on the other screen preserves the word and lets that screen resume. **Next shared section** skips empty resources. The web reader can close the session and return to the saved position, or take control after the 30-second writer lease expires.

The server keeps a revisioned snapshot and the most recent 1,024 command receipts. The clients advance words against a shared timeline between state polls. Reconnect reads the current snapshot, including after receipt eviction. Heartbeats record a recovery cursor while reading without moving the timeline. After a writer expires or the server restarts, playback pauses at the last saved cursor. Changes to the bookmark from outside the session require an explicit close and reopen. Only current text is served, with digest verification. The active writer can record completed words for that reader’s confirmed coverage. [Reading evidence](WP-04-READING.md#server-authorized-browser-reading-evidence)

Run `./ops/verify kavita-contract --wordperch` against a freshly built JVM and server web bundle. The Chromium fixture checks local playback on both screens, exact word transfer in both directions, scoped text access, writer fencing, TV reload and revocation. The JVM test covers restart, expiry, command replay and persisted checkpoints.

`python3 tests/integration/shared_tv_emulator.py` runs the same states in the Android TV 36 WebView. Set `WORDPERCH_TEST_EMULATOR` to an emulator serial and use a debug APK. The D-pad paired, accepted control from the web, resumed at the same word after a force-stop, saved a later word on pause, handed that word back and cleared the TV after revocation. The app flushes the new display cookie when the pairing exchange finishes.
