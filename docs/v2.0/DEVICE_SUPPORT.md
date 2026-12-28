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

## What differs from device to device

The book, its place, notes and chats are the same everywhere. These things differ on purpose ([#3](https://github.com/StevenBuglione/wordperch/issues/3)). What was tried on which device, and with which input, is in [Is WordPerch ready for its first release?](release-readiness.md#apps-and-devices)

| | iPhone and iPad app | Android phone and tablet app | Web reader | Android TV |
| --- | --- | --- | --- | --- |
| **Finding your way** | A phone has a bar at the bottom. An iPad has tabs at the top and, on its side, a menu that starts folded | The same as on a phone or an iPad | By the width of the window. A menu at the side starts open from 1,400 pixels | A menu that Back opens on Home |
| **Going back** | A swipe from the left edge, or the button | The system's Back. The page follows the finger on Android 16 and later. With three buttons at the bottom, the iPhone's swipe works too | The browser's own back, forward and swipe | The remote's Back |
| **In a book** | The button, or on a phone a pull down. A sideways swipe turns the page and never leaves | The same, and the system's Back without a preview | The same, and Escape. The pull works in a window the size of a phone | Back |
| **Focus for keys** | Only with a keyboard | Only with a keyboard | With Tab | Always one lit control. Closing a panel returns to the button that opened it |
| **Reading position** | Sent about a second and a half after the last turn, and every 10 seconds while Focus or Listen runs. Kept on the device while the server doesn't answer. [A turn right before the app is killed](WP-10-OPERATIONS.md#rehearsal-with-two-versions) can be lost | The same | The same | Sent to the server. A TV can't start without it and keeps no books |
| **How a book opens** | In the way it was last read on that device, silent until Play | The same | The same | As it was last read on the TV. A book last listened to there starts to speak |
| **Focus, at the end of a chapter** | The next chapter's title, then it goes on by itself after 8 seconds. It waits after three chapters without a touch, and always with a screen reader on | The same | The same. A browser counts as read aloud once the page's accessibility tree is on | The same, on a page of its own with buttons for the remote. Listen and Page end a chapter that way there too |
| **Live voice** | Yes, once an admin turned it on | The same | The same | No. Start it on a phone |
| **Dictation** | The keyboard's own microphone | A microphone in the message box | A microphone, in browsers that recognize speech | For search and notes |
| **Movement** | Stops with Reduce Motion | Stops when animations are off | Stops with the browser's reduced motion | Stops when animations are off |
| **Text size** | Follows the system's | Follows the system's | In a book, by the reader's own text size, as everywhere. Larger text set in the browser or system isn't checked | Follows the TV's, checked up to 1.3 times |
| **Books kept on the device** | Yes | Yes | Yes | None |
| **Vibration** | On touches that set or choose something | The same | None | None |
| **Screen reader** | VoiceOver. Labels are tested, no person has used it | TalkBack, the same | The browser's, the same | TalkBack, the same |
| **Your server's pages** | All of them | All of them | All of them | None. Use a phone or the web |

**Still open.** Nobody has tried these on a real device or with a person, or they aren't built yet:

| Gap | Issue |
| --- | --- |
| Touch, the edge swipe, vibration and sheets on a real phone | [#4](https://github.com/StevenBuglione/wordperch/issues/4), [#102](https://github.com/StevenBuglione/wordperch/issues/102), [#368](https://github.com/StevenBuglione/wordperch/issues/368) |
| A remote in someone's hand: focus after sleep, pairing and changing readers | [#5](https://github.com/StevenBuglione/wordperch/issues/5) |
| Safari on a real iPhone, and from the Home Screen | [#6](https://github.com/StevenBuglione/wordperch/issues/6) |
| Tablets, keyboards and turning the device on real hardware | [#7](https://github.com/StevenBuglione/wordperch/issues/7), [#294](https://github.com/StevenBuglione/wordperch/issues/294) |
| A person with VoiceOver or TalkBack | [#7](https://github.com/StevenBuglione/wordperch/issues/7) |
| Larger text set in the browser or the system, in the web reader | [#7](https://github.com/StevenBuglione/wordperch/issues/7) |
| How quickly each device answers, and frames it misses | [#75](https://github.com/StevenBuglione/wordperch/issues/75) |
| The letters and colours chosen on one device don't follow to the others | [#430](https://github.com/StevenBuglione/wordperch/issues/430) |
| Languages that run from right to left | [#226](https://github.com/StevenBuglione/wordperch/issues/226) |

How each one behaves in detail is in [Reader and UI behaviour](../tv-redesign/ux-lockdown-handoff.md#going-back).

**How the checks reached a server.** Browser, emulator and simulator checks use a throwaway server on the same computer over plain HTTP, or HTTPS with a certificate made for the test. The iPhone and the TV that a household update installs on reach their server over HTTPS.

## Go back on a phone or TV

A server and its web reader return to the build before with one command. An app doesn't: Android refuses a lower build number, and so does our own iPhone installer. So going back means the older code under a higher build number, installed over the newer app like any update.

1. Check out the commit of the older build and leave its code as it is.
2. Build it with `WORDPERCH_BUILD_NUMBER` set above every build that was ever installed on the device.
3. Sign it with the same key and install it in place. Don't uninstall the newer app first: that deletes what is only on the device.

The version line in About then shows the new number, not the older one. Say in the update's record which commit it was built from.

**What stays on the device.** Checked on December 27, 2026 on an Android phone emulator, without a connection when the older code came back. The code of build 290 was updated to 291, went back as 292 and was updated again as 293, with the server of 291.

- The app stayed signed in and kept its settings each time. Android refused the package with the older number.
- The older code opened the saved book at the page where the newer app had stopped. Its place and a Notebook page written before going back reached the server once there was a connection.
- A book marked as finished without a connection is the exception. Build 290 doesn't know that list, so the mark waited on the phone until 293 sent it.

Anything a newer build adds can wait like that. Before you go back, open the app with a connection so that it sends what it still holds.

`tests/integration/flutter_android_going_back.py` runs this check ([how to run it](../contributing/flutter-client.md#going-back-to-an-older-android-app)). **On a TV**, checked the same day on a TV emulator with the same four packages: the TV stayed paired each time and kept the listening speed, and the older code opened the book at the place the newer app had reached. Without its server the older code said that it can't reach it and didn't ask for a new pairing. A TV keeps no books, so it has no saved book to check.

The packages were profile builds with a temporary key. Going back hasn't been tried on a real TV, an iPhone or with the installed signing key.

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
