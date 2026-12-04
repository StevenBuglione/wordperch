# Wordperch

Wordperch is an EPUB reader for iPhone, Even G2 glasses, and the R1 ring. Read a page on your phone or see one word at a time on your glasses. Browse and download from a self-hosted Kavita library or import EPUBs on the iPhone. Wordperch saves downloaded books and your reading position for offline use.

The iPhone view shows a reading page with the active word highlighted, a chapter picker, text sizing, page swipes, speed controls, and chapter and book estimates. At up to 400 WPM the glasses show one centered word at your selected size with a bold focus letter. Above 400 WPM, fast mode uses the centered built-in glasses font. Returning to 400 WPM or lower restores your selected size. The pause screen labels the target WPM and the recent pace accepted by the Even bridge. Time estimates use the slower measured pace when available. A private library service lets the standalone app follow the active glasses session. It also keeps an exact Wordperch bookmark for each book edition and syncs a section-level position to Kavita through its existing KOReader endpoint.

On the glasses, tap to play or pause. During playback, scroll up to add 10 WPM and down to subtract 10. While paused, scroll to browse words. Choose **Reading speed** or **Text size** from the glasses menu, scroll to adjust it, and tap to return. **Search by voice** records one short title or author query. Tap to submit early, then scroll through the matches and tap a book to open it.

Wordperch opens at your last saved word on the glasses. It can recover your latest synced Wordperch bookmark on a fresh install when Tailscale is connected. The library opens from cache and refreshes when Kavita becomes reachable. A new book becomes readable after its download is verified, while Wordperch saves the offline copy in the background.

If you deploy the included Even widget, it shows your last synced book, chapter, and percent read. The expanded card also shows up to two other recently read books. After installing your Even build, assign R1’s long press to Wordperch in **Settings → Gesture Customization → Long-press → Ring**. Hold R1 to open your saved position.

## Test 505 WPM on the glasses

Open **505 WPM test** in the glasses menu. Lock the iPhone and tap the R1 to start. The run sends 505 numbered words using the same built-in font and playback clock as a book set to 505 WPM. At target pace it lasts about one minute. A tap ends the run early. Tap again from the result to return to your book or library. Your reading speed and bookmark belong to your book.

The glasses show the number of accepted updates, average accepted WPM, 95th-percentile gap and longest gap. **Last 505 WPM test** at the bottom of the Even app’s phone view saves the latest report locally. To measure visible WPM, use another camera at 120 fps or higher to record through a lens. Check that 001 through 505 appear in order, then divide 30,240 by the seconds between the first appearances of 001 and 505. Use the original recording timestamps. A long hold or a missing number is evidence even when the average looks good.

## Open the standalone home-screen build

In Safari, open your gateway’s `/flowread/reader/` page and use **Share → Add to Home Screen**. The hosted reader starts with the gateway serving that page. If it requires an access key, enter it under **Settings → Library connection**. The home-screen reader keeps downloaded books locally for offline reading.

## Build and test

Use Node 24, npm, and Python 3.9 or later. The optional devenv configuration pins Node 24.

```sh
npm ci
npm run check
python3 server/test_flowread.py
```

Run `npm run dev` to try the phone reader in a browser with a local EPUB. Fresh installs start without a remote library connection. To connect the standalone reader, go to **Settings → Library connection**, enter your own Wordperch gateway URL, and supply an access key if your gateway requires it.

```sh
npm run pack
npm run build:ios
```

### Connect a gateway from Even Hub

The default Even package supports local EPUBs. For a self-hosted build, add a `network` permission in your copy of `app.json` with the exact HTTPS origin of your gateway. Even Hub checks this origin before letting the app send a request. The allowlist grants access to an origin and does not prefill the library address. Enter the full gateway URL in Wordperch after installing the build. [Even Hub networking requirements](https://hub.evenrealities.com/docs/build/networking)

```json
{
  "name": "network",
  "desc": "Browse your self-hosted library and sync reading progress.",
  "whitelist": ["https://books.example.org"]
}
```

Set the package ID in `app.json` and the iOS bundle ID for your own developer accounts. Use `npm run pack` again to build the Even package, then upload it to your own Even Hub project. If you install the dashboard widget, also configure its two endpoint URLs in `public/widget/manifest.json`. The widget currently uses the Tailscale-authorized gateway.

Open `ios/App/App.xcodeproj` in Xcode and select a paired iPhone or an iOS Simulator. Physical-device builds require Apple Development signing.

## Library service

Run `server/flowread.py` on the machine that will host your library gateway. Supply a JSON object of string values by setting `FLOWREAD_CONFIG` to its path. Supply an OPDS feed and choose either Tailscale sign-in or a gateway access key. Keep the private configuration and SQLite file outside the repo.

| Variable | Value |
| --- | --- |
| `FLOWREAD_OPDS` | User-scoped Kavita OPDS feed or calibre Content server OPDS 1 feed |
| `FLOWREAD_OPDS_USER`, `FLOWREAD_OPDS_PASSWORD` | Optional OPDS login, such as an authenticated calibre Content server account |
| `FLOWREAD_TAILSCALE_LOGIN` | Exact Tailscale login for an instance behind Tailscale Serve |
| `FLOWREAD_GATEWAY_TOKEN` | Random access key for an instance behind an HTTPS reverse proxy. Enter the same key in Wordperch Settings. |
| `FLOWREAD_ALLOWED_ORIGINS` | Space-separated origins for the installed apps and hosted reader |
| `FLOWREAD_DB` | Service database path |
| `FLOWREAD_WEB_ROOT` | Optional built `dist` directory for the hosted standalone reader |
| `FLOWREAD_PORT` | Local port, defaults to 8785 |
| `FLOWREAD_KOSYNC_URL` | Optional existing Kavita KOReader base URL |
| `FLOWREAD_KOSYNC_USER`, `FLOWREAD_KOSYNC_KEY` | Existing KOReader sync credentials |
| `FLOWREAD_VOICE_EXECUTABLE`, `FLOWREAD_VOICE_MODEL` | Optional local `whisper-cli` executable and English Whisper model for voice search |

The gateway listens on loopback. Use [Tailscale Serve](https://tailscale.com/kb/1242/tailscale-serve) to expose it privately at `/flowread` and supply the verified Tailscale login. Replace the port in the Serve command if you change `FLOWREAD_PORT`.

```sh
FLOWREAD_CONFIG=/path/to/private-config.json python3 server/flowread.py
# In another terminal
tailscale serve --bg --set-path=/flowread http://127.0.0.1:8785
```

For access-key authentication, put the loopback service behind an HTTPS reverse proxy. Leave `FLOWREAD_TAILSCALE_LOGIN` unset unless Tailscale Serve is the proxy. The public HTTPS listener needs to pass through the `Authorization` header. Set `FLOWREAD_ALLOWED_ORIGINS` to the phone app or Even WebView origin, and include the gateway's HTTPS origin if you use the hosted reader. Give each library owner a separate gateway instance and database. Credentials for the upstream Kavita or Calibre OPDS feed stay in the gateway configuration.

### calibre Content server

Set `FLOWREAD_OPDS` on the gateway to the calibre server’s `/opds` address. Add its `library_id` query parameter to select a different calibre library. For an authenticated server, set the optional OPDS login in the gateway configuration and use HTTPS or a private local connection. The gateway browses titles and downloads existing EPUB files. Wordperch stores and shares its own exact bookmarks through the gateway. External KOReader sync is a separate feature that requires a compatible `/kosync` service and credentials. Use a separate gateway database for each upstream server or library. [calibre Content server documentation](https://manual.calibre-ebook.com/server.html)

## Compatibility

The first build targets text EPUBs. It renders clean paragraph text from the book spine. Print styling and inline illustrations are outside this reader view. Exact word position is shared between Wordperch clients running the same book edition. The Kindle uses the closest section Kavita's KOReader endpoint can exchange. Viewing a live glasses session in the separate iPhone app requires the private service. Downloaded books and phone-only reading work with no network.

## Credits

The Even app began with Josh Simmons’s MIT-licensed [G2 Pace Reader](https://github.com/jcpsimmons/g2-pace-reader). The original copyright notices are in [LICENSE](LICENSE). Ankit Chouhan’s [FlowRead plugin for KOReader](https://github.com/ankitchouhan1020/flowread) inspired the one-word reading experience on the Kindle.
