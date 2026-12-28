<p align="center">
  <img src="design/brand/web/brand/app-192.png" width="88" height="88" alt="WordPerch app icon">
</p>

<h1 align="center">WordPerch</h1>

<p align="center"><strong>Your books. Three ways to read.</strong></p>

<p align="center">
  <a href="#try-wordperch">Get started</a> ·
  <a href="https://github.com/users/StevenBuglione/projects/1">Project board</a> ·
  <a href="#devices">Devices</a> ·
  <a href="deploy/README.md">Self-hosting</a> ·
  <a href="docs/site/README.md">Reader guide site</a> ·
  <a href="docs/contributing/README.md">Contribute</a>
</p>

WordPerch is a self-hosted reader for ebooks, comics and audiobooks with personal accounts and a private notebook for each reader. Start a chapter on your tablet, listen on your phone, then pick up at the same word on your TV. Your notes and bookmarks come with you.

**Our mission is to make more room for reading in everyday life.** Whether you have five minutes on the train or an evening on the couch, choose the pace and format that fit. Your library stays on your own server.

<p align="center">
  <img src="docs/images/reader/page.png" width="31%" alt="Page shows a full screen of text from The River Gate with chapter progress">
  <img src="docs/images/reader/focus.png" width="31%" alt="Focus displays one word with adjustable reading speed">
  <img src="docs/images/reader/listen.png" width="31%" alt="Listen shows the book cover, chapter position and playback controls">
</p>

| Page | Focus | Listen |
| --- | --- | --- |
| Set the type, spacing and theme. Turn a page or jump straight to a bookmark. | Follow one word at a time. Choose your pace, pause and step back whenever you need. | Hear the book read aloud with your device’s voices and follow the highlighted text. |

Opening a book leaves playback paused. You decide when to start.

## Keep the thread of a book

- **Come back after a break.** Resume the same edition at your saved word. Use chapter references to revisit a passage without losing your place in a quiz.
- **Build a notebook as you read.** Keep a quote with your own thoughts, follow it back to the chapter, or turn it into a flashcard for later review.
- **Share a library with your household.** Each reader can [sign in to WordPerch](docs/v2.0/platform/independent-accounts.md) before connecting a library. WordPerch respects their library access and keeps reading progress and notes separate.
- **Read on your own terms.** The core reader, notebook and source-based study tools work without an AI account. Your own WordPerch server keeps track of the books you read.

## Devices

The first public beta, **0.1.0**, is [feature frozen](docs/v2.0/release-readiness.md#scope-of-010). No public binary or store app is available yet. You can [build the Linux bundle](deploy/server-manager.md) from source. The table describes what you can build and try today. See the [verification record](docs/v2.0/IMPLEMENTATION_STATUS.md) for the tests behind each platform.

| Device | How to read | Current status |
| --- | --- | --- |
| Desktop or mobile browser | Open `/reader/` on your server. Setup and administration are built in. | The Flutter reader includes a CanvasKit compatibility mode. See [browser checks](docs/contributing/flutter-client.md#mobile-browser-startup). |
| Android phone or tablet | Use the [Android app](apps/flutter/android) with touch controls and your device’s reading voices. | Android 8.0 or later. Debug and unsigned release APKs build. |
| Android TV | Pair the TV with your reader account and navigate with a directional remote. | Same Android APK with a TV layout. Tested in the emulator. |
| iPhone or iPad | Build the [native app](apps/flutter/ios) or use the web reader in a compatible browser. | Native target is iOS and iPadOS 17 or later. A native archive has been built. Safari, Home Screen and native reading still need a full physical-device check. |

The interface is in English and Spanish. The Spanish is a machine-made draft that no native speaker has [reviewed yet](docs/contributing/translations.md). Right-to-left languages aren't supported.

## Try WordPerch

[Run the disposable demo locally](docs/contributing/demo.md) to try three classic books without connecting your own library.

To install on a Linux computer from one file, without Docker or administrator rights, see [install and update WordPerch](deploy/server-manager.md).

For a fresh development install, use Git, Nix, Docker Engine and Docker Compose v2. Nix builds the server's image; tag it `wordperch-server:local` and Compose adds the reader to it. Start with [a folder of books](docs/v2.0/platform/folder-library.md), connect existing library servers or [run Kavita alongside WordPerch](deploy/README.md#managed-kavita).

```sh
git clone https://github.com/StevenBuglione/wordperch.git
cd wordperch
docker tag "$(docker load -q -i "$(nix build --no-link --print-out-paths .#wordperch-image)" \
  | sed -n 's/^Loaded image: //p')" wordperch-server:local
docker compose up --build -d --wait
docker compose logs wordperch
```

The log shows a setup link and code. They work once, for 15 minutes. Keep them private. Open the link on this computer, or paste it into the phone app if your server has an HTTPS address.

1. **Create a reader account.** Save your recovery code. You can open Notebook without connecting a library.
2. **Add books.** In **Your server → Libraries**, import files, index a read-only folder or connect [Kavita](docs/v2.0/platform/kavita-component.md) or [Stump](docs/v2.0/platform/stump-component.md). The [account and library guide](docs/v2.0/platform/account-library-review.md) explains permissions, ordering, duplicate review and recovery.
3. **Invite readers.** Open **Your server → People**. Give each reader their own invitation. Existing households can [add WordPerch sign-in](docs/v2.0/platform/independent-accounts.md#a-household-from-before) while keeping their place and notes.

You can skip any step after the first. Server admin shows **Finish setting up** until every step is done. The [setup guide](docs/v2.0/platform/household-setup.md) covers setting up from a phone. A TV that reaches the server before setup is finished shows a QR code that opens setup in a browser.

The default install listens on the Docker host’s loopback address. Follow the [private access guide](deploy/README.md#private-proxy-and-tailscale) to reach it from another device. The first start makes the server's encryption key. Back up the server data and that key, each in its own place, before upgrading.

## WordPerch Intelligence

A question about a character should lead you back to the passage that answers it. WordPerch brings explanations, recaps and quizzes into the reader with links to the text. You can keep an explanation in your notebook or check the evidence yourself.

Model-backed features depend on the permissions and models available to each reader. Personal provider sign-in and live voice are limited to isolated previews. They are disabled for everyday reading in the shipping builds. See [what works today](docs/v2.0/intelligence/implementation.md) and the [provider qualification record](docs/v2.0/intelligence/provider-lab.md).

## Build and contribute

Build an extension with the [plugin SDK](docs/v2.0/platform/plugin-kit.md) or explore [WordPerch Plugins](https://github.com/StevenBuglione/wordperch-plugins). The server includes a [reviewed offline collection](docs/v2.0/platform/plugin-collection.md) and supports private catalogs.

The [Rust server](crates) manages accounts, combines authorized libraries and serves the browser reader at `/reader/`. The browser, phone, tablet and TV clients use [Flutter](apps/flutter). They share [reader screens](apps/flutter/lib/reader) and [controls](apps/flutter/lib/kit.dart). The [client verification guide](docs/contributing/flutter-client.md) covers browser, device and upgrade checks.

Choose a [task ready to start](https://github.com/users/StevenBuglione/projects/1/views/2), [propose an improvement](https://github.com/StevenBuglione/wordperch/issues/new/choose) or see the [release plan](https://github.com/users/StevenBuglione/projects/1/views/4). Our [planning guide](docs/contributing/planning.md) explains how we track progress and review changes.

Start with the [code map](docs/contributing/README.md#find-the-code), [run a sample library](docs/contributing/README.md#run-a-sample-library) or [open WordPerch Studio](apps/flutter/README.md). [Install Lefthook](docs/contributing/releases.md#install-the-git-hooks) and run checks locally. GitHub Actions runs only Google Release Please to prepare release notes, version changes and GitHub prereleases.

Read [how WordPerch handles your data](PRIVACY.md) before connecting a private library or optional service.

## License and acknowledgments

WordPerch is [MIT licensed](LICENSE). The original Even app began with Josh Simmons’s [G2 Pace Reader](https://github.com/jcpsimmons/g2-pace-reader). Ankit Chouhan’s [FlowRead plugin for KOReader](https://github.com/ankitchouhan1020/flowread) inspired the one-word reading experience.
