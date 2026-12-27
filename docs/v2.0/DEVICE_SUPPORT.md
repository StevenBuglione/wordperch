# Device support during the beta

This record says, for each kind of device, how WordPerch reaches it, the oldest system it runs on, what "supported" means for it, and how a reader learns that a newer version exists (#45). Update it with any change to a device's update path or minimum version.

A merged commit, a GitHub prerelease and a device update are separate events. Release Please numbers releases and writes the changelog ([releases](../contributing/releases.md)). Nothing reaches a device until the server's owner installs an update ([household install](../../deploy/household/README.md)).

## Support levels

- **Verified:** every household update installs the build on a real device and checks it there.
- **Built:** every household update builds and tests the app, but it is checked on a real device only now and then. It should work, and problems are fixed, but an update can reach readers before anyone has opened it on that kind of device.
- **Not supported:** older systems, and devices below the minimum.

## By device

| Device | How it updates | Minimum | Level | How a reader learns about an update |
| --- | --- | --- | --- | --- |
| Web reader, in any browser | Served by your server at `/reader/`. A server update replaces it, and a reload picks it up: the page and loader are never cached, and each update's files have new names. `household patch-web` can repair only the browser between updates. | A browser with WebAssembly garbage collection: Chrome or Edge 119, Firefox 120, Safari 18.2 (iOS and iPadOS 18.2). An older browser sees "This browser needs a newer version of WebAssembly" instead of the reader. | Verified in Chromium on every update, and in WebKit when the release host has it ([browser checks](../../deploy/household/README.md#browser-checks)). Safari on a real iPhone is checked by hand. | A tab opened before an update shows the newer build in About, with "Reload this page to get it." |
| Android phone and tablet | The same app as the TV, from the same household build. There is no store release during the beta. The owner installs it in place with `adb install -r`, with the same signing key, so data stays. | Android 8.0 (API 26). | Built. The household tool installs on the TV only, and a physical phone update has no recorded evidence yet. | About: "A newer version is on your server … Ask your server's admin to install it on this phone" (or tablet). |
| Android TV | `household ship` or `push-tv`, each time with the owner's separate approval. It checks the app ID, the build is not debuggable, the signing certificate and app UID are unchanged, and the installed APK hash matches. | Android 8.0 (API 26), Android TV or Google TV. | Verified on the paired TV whenever it is updated. TV updates are approved separately, so the TV can be a build behind the server. | About on the TV: "… Ask your server's admin to install it on this TV." The TV has no browser, so it does not offer release notes. |
| iPhone and iPad | `household update` builds and signs the app on the owner's Mac and installs it on the configured iPhone. Another iPhone or an iPad is installed from Xcode by hand. TestFlight and the App Store are the owner's decision and not part of the beta. The [Home Screen web app](https://support.apple.com/guide/iphone/open-as-web-app-iphea86e5236/27/ios/27) is an alternative that updates like the web reader. | iOS and iPadOS 17.0 for the app; 18.2 for the web reader in Safari. | Verified on the configured iPhone in every update (installed version read back). An iPad is Built. | About: "… Ask your server's admin to install it on this phone" (or tablet). |

## The version line in About

Settings → About → WordPerch shows one quiet line:

- **`218 · Up to date`**, with the version (`0.1.0 Beta`) under it, when the app's build matches its server's or is newer.
- **`218`** with "A newer version is on your server (build 221)" and how to get it on this device, when the server runs a newer build.
- **`218`** alone when the server can't be reached. A development build (build 0, on either side) shows its version and compares nothing.

One household update builds the server, the web reader and the apps from one commit with one build number (`-PwordperchBuild`, or Xcode's `CURRENT_PROJECT_VERSION` for iPhone and iPad). So a higher server build means a newer app is waiting. The server reports its own at `GET /api/v2/release` (`{"version":"0.1.0","build":218}`). That needs no sign-in: the same number is already in the web reader the server serves.

## Release notes

Each server serves `/release-notes`: Release Please's `CHANGELOG.md` as it was when the server was built, as a plain page with no scripts. About links to it on every device except the TV. Until the first release is published, the page says there are no releases yet. The page names only the server's version and build, never a device, reader or address.

## Record each candidate

[Is WordPerch ready for its first release?](release-readiness.md) has what was tried on each system and device, and what wasn't.

Before an approved household update, or a prerelease, record these in the update's issue or PR. Keep the server address, device identifiers and personal books out of it.

- **Scope:** the issues and PRs included, and anything deliberately left out.
- **Version and build:** the Release Please version and the household build number.
- **Commit:** the tested `origin/main` commit.
- **Platforms:** each device above, with the evidence it got: verified on hardware, built and tested only, or not updated (for example the TV, held back).
- **Exclusions and limits:** personal-provider previews that stay off, features behind owner approval, and known problems carried forward.
