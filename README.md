# Wordperch

## WordPerch 2.0

**[Kotlin/Wasm](apps/web-kmp) is the only supported web client.** The browser runs the shared Compose Multiplatform screens for reading, setup and server administration at `/reader/`. Build and verify the production web app from the repository root with `./gradlew :apps:web-kmp:verifyWebDistribution`. On the NixOS workstation use `tools/dev/gradlew` in place of `./gradlew`.

See the [contributor handbook](docs/contributing/README.md#wordperch-20) for the Playground, test commands and local server. The [2.0 plan](docs/v2.0/README.md) and [verification ledger](docs/v2.0/IMPLEMENTATION_STATUS.md) track the work and release evidence.

## Legacy V1 reference

The remaining sections document the original reader, its packaging and the Python gateway for migration purposes. Root npm scripts, Vite, Capacitor and `dist/` belong to V1. Use the Gradle build above for all 2.0 web work.

Wordperch is an EPUB reader for iPhone, Even G2 glasses, and the R1 ring. Read a page on your phone or see one word at a time on your glasses. Import EPUBs or browse and download books from your own Kavita or calibre Content server. Wordperch saves downloaded books and your reading position for offline use.

The [contributor handbook](docs/contributing/README.md) covers the web and iPhone readers, both glasses transports, the Android TV companion, and the library gateway. Start there for architecture, local reproduction, debugging, and release verification.

On first launch, choose EPUB files, Kavita, or calibre. For a remote library, Wordperch provides a setup prompt and a downloadable agent skill selected for your source. You can change your choice in **Settings → Library source**. [Store description](STORE.md)

On iPhone, swipe or tap a page edge to turn the page. Tap the center or the page indicator to reveal the library, contents, text size, and Word mode controls. The sliders icon opens speed settings and chapter and book estimates. During playback, Wordperch highlights the current word in the page. At up to 400 WPM, choose 16, 20, 24, 28, 30, 40, 48 or 56 px for a centered word with a bold focus letter. Choose **System font** to use the glasses’ built-in type at any speed. Above 400 WPM, playback uses the built-in font automatically. Your size preference is restored when you slow down. The pause screen labels the target WPM and the recent pace accepted by the Even bridge. Time estimates use the slower measured pace when available. A private library service lets the standalone app follow the active glasses session. It also keeps an exact Wordperch bookmark for each book edition and syncs a section-level position to Kavita through its existing KOReader endpoint.

On the glasses, tap to play or pause. During playback, scroll up to add 10 WPM and down to subtract 10. While paused, scroll to browse words. Open **Quick actions → Reading controls** to change speed, text size or reading brightness. Scroll to preview your choice and tap to keep it. **Reading brightness** dims the word independently of the device’s brightness slider. **Search by voice** records one short title or author query. Tap to submit early, then scroll through the matches and tap a book to open it.

Wordperch opens at your last saved word on the glasses. It can recover your latest synced Wordperch bookmark on a fresh install when Tailscale is connected. The library opens from cache and refreshes when Kavita becomes reachable. A new book becomes readable after its download is verified, while Wordperch saves the offline copy in the background.

With a private gateway connected, the Even widget follows the book you open and displays its cover, chapter and percent read. Offline changes are queued for reconnection. Even checks for widget updates at one-minute intervals while the host is running. The expanded card also shows up to two other recently read books. After installing your Even build, assign R1’s long press to Wordperch in **Settings → Gesture Customization → Long-press → Ring**. Hold R1 to open your saved position.

The [cross-device product audit](docs/product-audit/README.md) includes current UI captures, verified defects, fixes and hardware release criteria.

## Open the standalone home-screen build

In Safari, open your gateway’s `/wordperch/reader/` page and use **Share → Add to Home Screen**. The hosted reader starts with the gateway serving that page. If it requires an access key, enter it under **Settings → Library connection**. The home-screen reader keeps downloaded books locally for offline reading.

## Build and test

Use Node 24, npm, and Python 3.10 or later. Use Python 3.11 or later for the Synology backup helper. The optional devenv configuration pins Node 24.

```sh
npm ci
npm run check
python3 -m unittest discover -s server
```

Run `npm run dev` to try the phone reader in a browser with a local EPUB. Fresh installs start without a remote library connection. To connect the standalone reader, go to **Settings → Library connection**, enter your own Wordperch gateway URL, and supply an access key if your gateway requires it.

```sh
npm run pack
npm run build:ios
```

### Connect a gateway from Even Hub

For personal use, the [Wordperch Tailnet Setup agent skill](.agents/skills/wordperch-tailnet-setup/SKILL.md) walks through connecting your own Kavita or calibre library. Open this checkout in an agent that supports skills and ask it to use `$wordperch-tailnet-setup`. The [shared-package pilot](.agents/skills/wordperch-tailnet-setup/references/shared-hostname.md) uses one Even build across personal tailnets. Tailscale split DNS points its fixed hostname to each reader's own gateway, with HTTPS managed locally by Caddy. [Tailscale Personal plan](https://tailscale.com/docs/account/manage-plans/free-plans-discounts)

The default Even package supports local EPUBs. For a direct connection to a particular gateway, add a `network` permission in your copy of `app.json` with that gateway's exact HTTPS origin. Enter the full gateway URL in Wordperch after installing the build. [Even Hub networking requirements](https://hub.evenrealities.com/docs/build/networking)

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
| `FLOWREAD_LOG_DENIED_ORIGINS` | Set to `1` temporarily to diagnose WebView origin rejections |
| `FLOWREAD_DB` | Service database path |
| `FLOWREAD_WEB_ROOT` | Optional built `dist` directory for the hosted standalone reader |
| `FLOWREAD_PORT` | Local port, defaults to 8785 |
| `FLOWREAD_KOSYNC_URL` | Optional existing Kavita KOReader base URL |
| `FLOWREAD_KOSYNC_USER`, `FLOWREAD_KOSYNC_KEY` | Existing KOReader sync credentials |
| `FLOWREAD_VOICE_EXECUTABLE`, `FLOWREAD_VOICE_MODEL` | Optional local `whisper-cli` executable and English Whisper model for voice search |

The gateway listens on loopback. Use [Tailscale Serve](https://tailscale.com/kb/1242/tailscale-serve) to expose it privately at `/wordperch` and supply the verified Tailscale login. Replace the port in the Serve command if you change `FLOWREAD_PORT`. On an existing installation, keep its old Serve mount available for saved connections and home-screen shortcuts.

```sh
FLOWREAD_CONFIG=/path/to/private-config.json python3 server/flowread.py
# In another terminal
tailscale serve --bg --set-path=/wordperch http://127.0.0.1:8785
```

For access-key authentication, put the loopback service behind an HTTPS reverse proxy. Leave `FLOWREAD_TAILSCALE_LOGIN` unset unless Tailscale Serve is the proxy. The public HTTPS listener needs to pass through the `Authorization` header. Set `FLOWREAD_ALLOWED_ORIGINS` to the phone app or Even WebView origin, and include the gateway's HTTPS origin if you use the hosted reader. Give each library owner a separate gateway instance and database. Credentials for the upstream Kavita or Calibre OPDS feed stay in the gateway configuration.

### calibre Content server

Set `FLOWREAD_OPDS` on the gateway to the calibre server’s `/opds` address. Add its `library_id` query parameter to select a different calibre library. For an authenticated server, set the optional OPDS login in the gateway configuration and use HTTPS or a private local connection. The gateway browses titles and downloads existing EPUB files. Wordperch stores and shares its own exact bookmarks through the gateway. External KOReader sync is a separate feature that requires a compatible `/kosync` service and credentials. Use a separate gateway database for each upstream server or library. [calibre Content server documentation](https://manual.calibre-ebook.com/server.html)

## Compatibility

The first build targets text EPUBs. It renders clean paragraph text from the book spine. Print styling and inline illustrations are outside this reader view. Exact word position is shared between Wordperch clients running the same book edition. The Kindle uses the closest section Kavita's KOReader endpoint can exchange. Viewing a live glasses session in the separate iPhone app requires the private service. Downloaded books and phone-only reading work with no network.

## Credits

The Even app began with Josh Simmons’s MIT-licensed [G2 Pace Reader](https://github.com/jcpsimmons/g2-pace-reader). The original copyright notices are in [LICENSE](LICENSE). Ankit Chouhan’s [FlowRead plugin for KOReader](https://github.com/ankitchouhan1020/flowread) inspired the one-word reading experience on the Kindle.

### Reading notebook and chapter quizzes

Use the pencil in the iPhone reading controls or **Dictate note** in the G2 menu. With Bluetooth connected, an offline recording stays queued on the iPhone until the private gateway can transcribe it. **Notebook** opens the current book’s notes. The gateway reads edits and renames from the same Markdown files. When an edit conflicts, open the note on iPhone to review both versions.

The default vault is `Wordperch Vault` beside the gateway database. Set `WORDPERCH_VAULT` to an existing vault directory to use its `Wordperch Notes` folder. The gateway process needs read/write access. Keep the note identity in its Markdown properties. Dictation uses the same local whisper.cpp executable and model as voice search.

Open **Chapter quiz** on the glasses or iPhone to choose an AI model and difficulty. **Easy** asks for facts stated in the passage, **Standard** checks understanding, and **Hard** asks you to draw an inference from the text. The reader remembers your choices on this installation. The same model choice applies to **Talk it through** in the iPhone notebook.

For chapter quizzes and note discussions, set `WORDPERCH_AI_URL` in the gateway configuration. Set `WORDPERCH_AI_ADAPTER` to `ollama` for its full chat endpoint or `openai` for a chat-completions-compatible endpoint, with `WORDPERCH_AI_MODEL` and optionally `WORDPERCH_AI_KEY`. Set `WORDPERCH_AI_MODELS` to a comma-separated list of model IDs to offer alongside the server default. The gateway accepts only models from that list, the configured default, or Ollama's installed model inventory when no explicit list is configured. For an OpenAI-compatible router, use its exact chat model IDs. Restart the gateway after editing the configuration. The default `http` adapter sends JSON containing `task`, `passage`, `thought`, and the chosen or configured `model` when present. Quiz requests also include `difficulty` (`easy`, `standard`, or `hard`). Custom harnesses should use those fields when routing the request and generating the question. For `quiz` return a question, two choices, a zero-based answer index and an exact evidence quotation. For `discuss` return a `reply` string. Previously generated quizzes are available offline at their saved chapter location. A new quiz uses the current chapter through the current word, with up to three questions sampling the beginning, middle, and end of longer chapters.


### Codex, Claude Code, Copilot and Antigravity

Install the providers you want on the gateway host and authenticate each CLI under the account that runs the gateway. Give each provider a separate Wordperch profile home. Keep it free of project files, hooks, plugins and MCP configuration. Use the provider's supported local sign-in or a private service environment for keys. Book excerpts and note text go to the provider you select.

Add profiles to the gateway's JSON configuration. Omit any provider you haven't set up. Use absolute paths visible to the gateway account.

```json
{
  "WORDPERCH_AI_CLI_PROFILES": {
    "codex": {"executable": "/usr/local/bin/codex", "home": "/var/lib/wordperch/cli/codex"},
    "claude": {"executable": "/usr/local/bin/claude", "home": "/var/lib/wordperch/cli/claude"},
    "copilot": {"executable": "/usr/local/bin/copilot", "home": "/var/lib/wordperch/cli/copilot"},
    "agy": {"executable": "/usr/local/bin/agy", "home": "/var/lib/wordperch/cli/agy"}
  }
}
```

- Run each provider's normal login in its profile. For Codex set `HOME` and `CODEX_HOME="$HOME/.codex"`. For Claude set `HOME` and `CLAUDE_CONFIG_DIR="$HOME/.claude"`. For Copilot set `HOME` and `COPILOT_HOME="$HOME/.copilot"`. Antigravity uses `HOME`.
- Codex lists models through its app server. Antigravity reads the account's `agy models` output. Copilot uses the SDK over the installed CLI. Claude uses the Claude Agent SDK to read the CLI's model picker. Install their SDKs beside `server/cli-models.mjs` on Node.js 22 or later with `npm install --no-save --prefix /path/to/wordperch/server @github/copilot-sdk@1.0.34 @anthropic-ai/claude-agent-sdk@0.3.337`. The version must support the installed CLI. Set `WORDPERCH_AI_NODE` if the gateway needs an absolute Node path.
- To override discovery, add a `"models": ["model-id-one", "model-id-two"]` array under that provider. This accepts model IDs and aliases from the CLI, including variants such as `[1m]`. Each configured provider also offers its CLI default. The provider account determines which selections can run.
- For Antigravity, merge this into the dedicated profile's `.gemini/antigravity-cli/settings.json`. Wordperch checks the deny rules before running a prompt.

```json
{
  "permissions": {
    "deny": ["read_file(*)", "write_file(*)", "command(*)", "unsandboxed(*)", "read_url(*)", "execute_url(*)", "download_url(*)", "mcp(*)"]
  }
}
```

Restart the gateway, then reopen the AI model picker. Each entry names its provider. To choose a gateway-wide default, set `WORDPERCH_AI_DEFAULT` to an exact picker ID, such as `cli:codex:default`. The existing HTTP model remains the default when both routes are configured and no override is set.
