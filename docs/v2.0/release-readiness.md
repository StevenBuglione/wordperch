# Is WordPerch ready for its first release?

**Recommendation of December 27, 2026: not yet.** This page collects the proof for [#45](https://github.com/StevenBuglione/wordperch/issues/45) and [#81](https://github.com/StevenBuglione/wordperch/issues/81). The owner decides. Nothing here publishes, signs or installs anything.

The server is close: it installs, updates, goes back and restores without losing what readers wrote, on throwaway Linux machines. What's missing is a release key, the owner's answers, and people with devices. Nobody has recorded reading a whole chapter on a real iPhone, an Android phone or a TV with its remote, and no screen reader has been used by a person.

## Scope of 0.1.0

On December 28 the owner froze product features at build 301. New capabilities and unfinished expansions move past 0.1.0. Leave their issues open. Fix defects, protect reading positions and personal data, and verify installation, recovery, accessibility and existing workflows. Documentation, the isolated demo, the trailer and store packaging can proceed alongside stabilization.

The initial download targets a Linux server with the browser reader. TestFlight and Google Play testing each need their own signed candidate, device results and approval. Store preparation does not expand the support promise for the first download. Keep personal providers disabled by default.

The assessment below describes build 296 unless it names another build. On December 28, build 300 (`25fcfea81`) passed after a repeat of the page and browser checks. For 301, the iPhone archive at `dd2cec5b9` passed the archive check. That revision failed the Rust coverage check. The correction changed tests only. An archive alone provides no evidence of a successful store or device install.

### Build 301 verification

On December 28, 2026, [`43b8b4e3e`](https://github.com/StevenBuglione/wordperch/commit/43b8b4e3ece2f414227c3ad4f56934919a44d11c) passed the full local gate in 22 minutes and reached `main`. The gate ran 5,344 Rust tests successfully with 41 skipped, 11,538 Flutter tests across 736 files and 38 browser tests. All 55 checked crates met their original coverage floors, including jobs-api at 97.20% and telemetry at 91.31%. The notebook timing, Focus, and Notes failures from the previous attempt did not recur.

The Linux x86-64 bundle for build 301 passed the separate two-reader demo check, including expiration, guest isolation and restrictions on administration and AI. Its manager and compressed application files match the earlier local preview from `7ac880811`. The bundle is unsigned. The [store packaging rehearsal](../contributing/store-candidates.md), [US review](../legal/us-launch-review.md), [demo](../contributing/demo.md) and [site](../site/README.md) are separate from the gate. The result does not qualify a public release or a device rollout.

See [the final candidate checklist](https://github.com/StevenBuglione/wordperch/issues/86) before tagging. Review any unresolved defects individually, especially recovery, permissions and loss of progress. Keep the release PR open until its closing references, evidence and owner approval are in order.

## In short

**Proven on Linux**, in virtual machines and browsers, with made-up books and readers:

- Setting up a server from nothing to an open book passed on Debian 12, Ubuntu 24.04 and Fedora 45. The one-line install command was tried on Debian and Ubuntu. The release page and Tailscale were stand-ins.
- An update survives a power cut, a full disk and a lost connection, and goes back with what readers wrote since.
- From the app, on an emulator: updating, going back once, and four refusals: a changed file, a wrong signature, no connection and a full disk.
- The bundles for x86-64 and ARM are built and signed with a throwaway key. The unsigned ARM bundle of build 296 (`5d4d10c75`) passed set-up, reading, backup, restore and restarts, but only on an [emulated ARM processor](platform/server-manager.md#the-bundle-for-arm) without an ARM kernel. No ARM computer has run it.
- A server contacts nobody by itself, except GitHub when it looks for a new release.
- Chromium, Firefox and WebKit on Linux read books, also without a connection.

**Waits for the owner:**

- The release key: make it, keep it safe, and sign.
- Which open issues can wait. On December 27 there were about 150 open ones.
- Whether readers may use their own Claude plan ([#69](https://github.com/StevenBuglione/wordperch/issues/69)), and whether anyone but the owner may use a ChatGPT plan ([#170](https://github.com/StevenBuglione/wordperch/issues/170)).
- Whether the licence texts and the archive of sources may be published with the release ([#347](https://github.com/StevenBuglione/wordperch/issues/347)).
- Whether asking to join and signing in with Google, Microsoft or GitHub can wait ([#336](https://github.com/StevenBuglione/wordperch/issues/336), [#335](https://github.com/StevenBuglione/wordperch/issues/335)).
- One sitting with an iPhone, the TV and a computer. A [throwaway server](../contributing/sitting-machine.md) and [made-up books for it](../contributing/one-sitting.md) are ready.
- The yes to [merge the release PR](../contributing/releases.md#merge-the-first-release).

**Nobody has it, as far as we know:** a real Android phone, an iPad, an Android tablet, a Raspberry Pi or other ARM computer, Firefox on Windows or a Mac, Safari on a Mac, or a fluent Spanish reader. The [notes for the first release](first-release-notes.md) say so for each.

## What was looked at

| | |
| --- | --- |
| Version | `0.1.0`, a prerelease |
| Commit | `main` as it was on December 27, 2026, at `5d4d10c75`, which is build 296. The full local gate passed there at 13:49, with 9,849 app tests. Of the 66 daily browser checks 64 passed. `flutter_listen.py` looked for Start where the page rightly said Resume. The corrected script passed on the same build in Chromium 156 and WebKit 27.2. `flutter_firefox.py` didn't run, because it found no Firefox there. Many findings below come from earlier builds. The linked record has the date or the build. The owner's own server follows `main` |
| The candidate | **None is chosen.** The release pull request moves with every push. [#86](https://github.com/StevenBuglione/wordperch/issues/86) repeats the checks on its last commit. **It must not be merged as it stands:** it would close unfinished issues ([why, and the safe way](../contributing/releases.md#merge-the-first-release)) |
| Left out | App Store, TestFlight and Google Play. macOS and Windows servers ([#348](https://github.com/StevenBuglione/wordperch/issues/348)). AI accounts and live voice, which stay off until an admin turns them on and have [their own list](intelligence/support.md) |

## What the words mean

- **Real:** done on the real device or system, and recorded.
- **Tested:** the real program ran in a virtual machine, a real browser engine or a command that checks it.
- **Stand-in:** an emulator, a simulator or a pretend service took the place of the real thing.
- **Not tested:** nobody has recorded it.

## The server

| System | State | Proof |
| --- | --- | --- |
| Debian 12, Ubuntu 24.04 and Fedora 45, x86-64 | Tested: set up, update, power cuts, going back, uninstall | [Server manager](platform/server-manager.md#where-the-code-is), December 24 |
| Ubuntu 24.04, from one command to an open book in the app | Stand-in for Tailscale, the release page and the phone. The server was real | [#344](https://github.com/StevenBuglione/wordperch/issues/344#issuecomment-8119624654), December 27 |
| AI programs on a fresh Ubuntu 24.04 | Its own Podman 4.9.3 installs and the server accepts it. No AI program was started with it | [Podman](platform/agent-runtime.md#without-a-working-podman-and-through-an-update) |
| Installing and updating from a signed release | Stand-in: a page on the test machine and a throwaway key. Nothing was downloaded from GitHub | [Releases](platform/server-manager.md#releases), [#346](https://github.com/StevenBuglione/wordperch/issues/346#issuecomment-8119625301) |
| NixOS, x86-64 | Tested, only for taking over an older server. It needs `nix-ld` | [Takeover](platform/server-takeover.md) |
| Other Linux with systemd and glibc 2.28 or newer | Should work. Not tested | [Install guide](../../deploy/server-manager.md) |
| Linux on 64-bit ARM, such as a Raspberry Pi | Built and signed with a throwaway key. The unsigned bundle of build 296 worked on an emulated ARM processor, with an x86-64 kernel and Nix's C library. Never run on such a computer. The secure address, updates and AI programs weren't tried | [The bundle for ARM](platform/server-manager.md#the-bundle-for-arm), December 27 |
| Docker Compose | Tested on Linux x86-64 | [Verification record](IMPLEMENTATION_STATUS.md) |
| macOS, Windows | Not supported | [#348](https://github.com/StevenBuglione/wordperch/issues/348) |
| Kavita 0.9.1.4 | Tested against the unmodified program | [Kavita](platform/kavita-component.md) |
| Other Kavita versions | Not tested | |
| 20,000 books | Tested with a generated library and a pretend Kavita | [Large libraries](platform/large-libraries.md) |
| A secure address through Tailscale | Real account, tried once with a browser. No phone, music or voice through it | [Server address](platform/server-address.md#checking-and-updating-it) |

## Which versions go together

A web reader always comes from its server, so the two have the same version. The phone and TV apps update on their own, and either side can be the newer one.

| Pair | State | Proof |
| --- | --- | --- |
| Build 296 with the app or the server of December 24, 2026 (`500fab108`, the last version before Updates) | Tested as contracts: every call the app makes is compared both ways. No old app was run for it, and the versions in between aren't compared one by one | [Apps from before and after](platform/server-manager.md#apps-from-before-and-after), `test_app_versions.py`, passed for build 296 |
| Builds 287 to 295 | Tested by running some pairs, named under [the review](#the-review-81-asks-for) | [Rehearsals](WP-10-OPERATIONS.md#rehearsal-with-two-versions) |
| An app from before `500fab108` | Not compared, so nothing is promised. Where a request had to go, the server answers `app_update_required` and the app says to update it | the same |
| An older server on the data of a newer one | Going back does this. If the update changed the database, the older server refuses it, and the backup from before the update returns with what readers wrote since | [Server manager](platform/server-manager.md) |

Once there are releases, each one joins that comparison ([#346](https://github.com/StevenBuglione/wordperch/issues/346)).

## Browsers

The page needs Chrome or Edge 119, Firefox 120 or Safari 18.2. [Those numbers](DEVICE_SUPPORT.md#by-device) come from what the page needs. The oldest versions haven't been run.

| Browser | State | Proof |
| --- | --- | --- |
| Chromium 156 on Linux | Tested, the most of all | [Client checks](../contributing/flutter-client.md#verify-locally) |
| Chrome and Edge, any system | Not tested. They share Chromium's engine | |
| Firefox 157 and 159 on Linux | Tested: links, history, reading offline, speed on NVIDIA and Intel graphics | [Startup and updates](../contributing/flutter-client.md#browser-startup-and-updates), [#362](https://github.com/StevenBuglione/wordperch/issues/362#issuecomment-8024121027) |
| Firefox on Windows, macOS and Android | Not tested | [#362](https://github.com/StevenBuglione/wordperch/issues/362) |
| WebKit 27.2 on Linux | Tested. It is Safari's engine, not Safari | [Client checks](../contributing/flutter-client.md#mobile-browser-startup) |
| Safari on iOS 26.5 and 27.2, and the Home Screen app | Stand-in: iPhone and iPad simulators | [Safari launch](../contributing/flutter-client.md#safari-launch-on-apple-simulators), [#358](https://github.com/StevenBuglione/wordperch/issues/358#issuecomment-8027088454) |
| Safari on a real iPhone, iPad or Mac | Not tested with this reader | [#6](https://github.com/StevenBuglione/wordperch/issues/6) |

## Apps and devices

| Device | State | Proof |
| --- | --- | --- |
| iPhone, iOS 17 or newer | Real: the app was updated in place and kept its identity. Reading, listening, calls and turning the phone: simulator only | [#253](https://github.com/StevenBuglione/wordperch/issues/253#issuecomment-7856885807), [#4](https://github.com/StevenBuglione/wordperch/issues/4) |
| iPad | Stand-in: simulator | [Study checks](intelligence/qualification.md), [#294](https://github.com/StevenBuglione/wordperch/issues/294) |
| Android phone, Android 8 or newer | Stand-in: Android 16 emulator, also for setting up, updating and going back. In a debug build of 296's code, by touch, a sample book opened, turned a page, played and paused in Focus, and closed again on the same page. Never updated on a real phone | [#4](https://github.com/StevenBuglione/wordperch/issues/4#issuecomment-8102607123), [device support](DEVICE_SUPPORT.md#by-device) |
| Android tablet | Stand-in: emulator. On 2026-12-27 with build 298's code (bf71e094c) on a Pixel Tablet profile: signing in, two pages side by side, a chapter played in Focus to its end, finishing the book, then Home, Library and Notebook both ways up | [Interrupted edits](../contributing/flutter-client.md#interrupted-notebook-edits) |
| Android TV | Real, in part: on a Sony BRAVIA a script sent the remote's keys. Library, a book, Back and sleep worked. Pairing, playing and changing readers: emulator only. On 2026-12-27 with build 298's code (bf71e094c) on the emulator: pairing by code, a chapter played in Focus to its end and finishing the book. `flutter_native.py tv` passed too. Whether Listen can be heard wasn't checked | [#5](https://github.com/StevenBuglione/wordperch/issues/5#issuecomment-8103315317) |
| Samsung, LG and Apple TV | Not supported | [#115](https://github.com/StevenBuglione/wordperch/issues/115) |

The oldest Android and iOS versions haven't been run. The iPhone app can't be downloaded: someone with a Mac has to build and sign it. Everyone else uses the web reader.

| Input | State |
| --- | --- |
| Mouse and keyboard in a browser | Tested |
| Touch | Stand-in: emulators and simulators. The edge swipe, the keyboard following a finger and haptics need a real phone ([#102](https://github.com/StevenBuglione/wordperch/issues/102), [#220](https://github.com/StevenBuglione/wordperch/issues/220), [#368](https://github.com/StevenBuglione/wordperch/issues/368)) |
| A TV remote in someone's hand | Not tested ([#5](https://github.com/StevenBuglione/wordperch/issues/5)) |
| A keyboard on a real iPad or Android tablet | Not tested ([#294](https://github.com/StevenBuglione/wordperch/issues/294)) |

## Books and sound

| What | Limit | Proof |
| --- | --- | --- |
| EPUB | Up to 32 MB. Copy-protected books are refused with a message. WordPerch sets the text itself, so a book's own layout and fonts aren't shown ([#369](https://github.com/StevenBuglione/wordperch/issues/369)) | [Formats](platform/ebook-formats.md) |
| KEPUB and FB2 | Read as an EPUB, up to 32 MB | [Formats](platform/ebook-formats.md) |
| Kindle books | Refused with a message | [#210](https://github.com/StevenBuglione/wordperch/issues/210) |
| PDF | Up to 32 MB. Up to 5,000 pages as text. Scanned ones show their pages and need the server | [PDF](platform/pdf-reading.md) |
| Comics | CBZ, CB7 and CBR, up to 512 MB | [Comics](platform/comic-reading.md) |
| Audiobooks | MP3, M4A, M4B, FLAC, Ogg, Opus and WAV. Copy-protected ones are listed and can't be played | [Audiobooks](platform/audiobooks.md#which-files) |
| Ogg on an iPhone or in Safari | Doesn't play. The page says so | [Which device plays which format](platform/audiobooks.md#which-device-plays-which-format) |
| WAV | Not tested in a player | the same |
| Sound from a real phone, tablet or TV, headphones, calls, the lock screen | Not tested | [#4](https://github.com/StevenBuglione/wordperch/issues/4), [#113](https://github.com/StevenBuglione/wordperch/issues/113) |

## Without a connection

- **Works, tested in Chromium and WebKit and on an Android emulator:** the open chapter and the next one, and any text or comic kept on the device. A place read offline arrives later ([#93](https://github.com/StevenBuglione/wordperch/issues/93#issuecomment-8111397834)).
- **Works, tested in Chromium and WebKit:** a saved explanation opens after the connection is cut, and a card answered offline is sent once, also after its tab was closed ([#85](https://github.com/StevenBuglione/wordperch/issues/85)).
- **Signing out** removes the books kept on that device. A place that wasn't sent yet waits for its reader ([devices](platform/devices.md#signing-a-device-out)).
- **Doesn't work:** scanned PDFs, the Notebook in a page that was reloaded without a connection, a TV that starts without the server, and anything after 30 days without the library ([limits](platform/offline.md#limits)).
- **Can be lost:** a page turned less than two seconds before the app is killed ([rehearsal](WP-10-OPERATIONS.md#rehearsal-with-two-versions)).
- **Not tested:** a real phone, tablet or TV, and an iPhone or iPad at all ([#4](https://github.com/StevenBuglione/wordperch/issues/4), [#294](https://github.com/StevenBuglione/wordperch/issues/294)). A TV keeps no books on purpose.

## Reading with assistive technology

Labels, order, large text and Reduce Motion are checked by widget tests and in browsers. **No recorded check has a person using VoiceOver, TalkBack or Switch Access.** Typing with a screen reader's view on was tested, without a screen reader ([#366](https://github.com/StevenBuglione/wordperch/issues/366#issuecomment-8103295990)).

What a reader can use instead: Listen in place of Page, Focus for one word at a time, larger text and spacing, their own fonts, and a keyboard in a browser. At the largest text size, tests check that words stay whole on the server's pages ([#373](https://github.com/StevenBuglione/wordperch/issues/373)) and on Home, Library, Search and the pages beside them ([#376](https://github.com/StevenBuglione/wordperch/issues/376)). Other pages weren't all looked at that way. The Spanish text was drafted by a machine and nobody fluent has read it ([#224](https://github.com/StevenBuglione/wordperch/issues/224)). There is no right-to-left layout ([#226](https://github.com/StevenBuglione/wordperch/issues/226)).

## The review #81 asks for

| Topic | Result |
| --- | --- |
| Cold start | Measured before the new opening was added: about 1.6 s to a usable Home in Chromium and 0.8 s to the first picture on an Android emulator, [measured on Linux](../contributing/flutter-client.md#browser-startup-and-updates) by December 16. No real device. The [new opening](platform/web-opening.md) was measured in Chromium and WebKit, and three of its goals for speed and smoothness aren't shown in both yet. In Chromium on Linux it costs a second visit next to nothing: the first page had its content after 0.72 s with a graphics card and 1.14 s without one, against 0.76 and 1.11 s without the opening ([#386](https://github.com/StevenBuglione/wordperch/issues/386)) |
| Reading again and again | Places survive reloads, restarts and updates in tests. Build 299 on an Android emulator completed 14 rounds of page turns in 34 minutes with the right saved place every time. Average process memory rose from 259 to 264 MiB. A separate 28-minute idle run went from 262 to 264 MiB. The measurements do not establish a leak or explain intermittent freezes when closing a book. Repeat on a physical phone before Android distribution |
| Two devices, one reader | `tests/integration/flutter_two_devices.py` passed on 2026-12-27: the Android app on an emulator and Chromium at once, with the app of `fix/letters-after-save` and the server of build 295. The phone read and changed a note without a connection while the browser went further, changed the same note and the server restarted. Nothing newer was replaced, the note asked which version to keep, going back on purpose reached the phone, and a second reader saw none of it. Not on real devices, an iPhone or a TV |
| Old and new versions together | [Tested](WP-10-OPERATIONS.md#rehearsal-with-two-versions) with apps up to 290 to 291 and back, also without a network and with a full disk. From 289 to 291 the server alone. From 291 to 292 and from 294 to 295, back and forward again with a script in place of the app. The apps were web readers. On an Android emulator the app of 290 and of 291 also [went back and forth](DEVICE_SUPPORT.md#go-back-on-a-phone-or-tv) with the server of 291 |
| Updating the server and the iPhone together | [Stand-in](WP-10-OPERATIONS.md#rehearsal-of-the-household-updater) for the Mac and the phone. The server was real |
| A signed TV update | Real on [December 19](https://github.com/StevenBuglione/wordperch/issues/253#issuecomment-7856885807) and [December 27](WP-10-OPERATIONS.md#rehearsal-with-a-television). With mixed versions on an emulator |
| Restore on another computer | [Tested](WP-10-OPERATIONS.md#rehearsal-of-december-27-2026) on December 27 with the release bundle of build 295, Kavita included: every check passed. Also without the encryption key, with a wrong one, and with the right one back |
| Locking the phone app | [Tested](platform/app-lock.md#checks) on an Android emulator with a fingerprint and in an iPhone simulator with Face ID. No real finger or face |
| Privacy | Tests keep readers apart, and keep secrets and book text out of records ([verification record](IMPLEMENTATION_STATUS.md)). What a reader or an admin closed stays closed when a backup is restored ([#433](https://github.com/StevenBuglione/wordperch/issues/433)) |
| Whom a server contacts | [Recorded](platform/server-manager.md#what-a-server-contacts-by-itself) at a virtual machine's network card: nobody, from setup to removal. Last repeated on December 27, on Debian 12 without internet |

Release Please is still the only GitHub Action.

## Open risks

"Before" means it should be settled before the first release. "Say so" means the release notes can name it.

| Risk | When | Who | Issue |
| --- | --- | --- | --- |
| There is nothing to download: no release key and no published bundle | Before | The owner makes the key, signs and approves | [#347](https://github.com/StevenBuglione/wordperch/issues/347), [#86](https://github.com/StevenBuglione/wordperch/issues/86) |
| Merging the release PR as it stands closes unfinished issues, 29 of them when last counted on December 27, and its list has only the last day's changes | Before | The team replaces its text right before the merge and checks that nothing would be closed ([the safe way](../contributing/releases.md#merge-the-first-release)) | [#86](https://github.com/StevenBuglione/wordperch/issues/86) |
| Nobody has read on a real iPhone, in the app and in Safari, and written down what happened | Before | Someone with an iPhone, about an hour | [#4](https://github.com/StevenBuglione/wordperch/issues/4), [#6](https://github.com/StevenBuglione/wordperch/issues/6) |
| Issues that are neither done nor put off. On December 13 the owner decided to wait for that | Before | The owner says what can wait | [#86](https://github.com/StevenBuglione/wordperch/issues/86) |
| A person with a screen reader may meet a page they can't use | Before, one short walk. Otherwise say so | Someone with VoiceOver or TalkBack | [#7](https://github.com/StevenBuglione/wordperch/issues/7), [#31](https://github.com/StevenBuglione/wordperch/issues/31) |
| Android phones: emulator only | Say so | Someone with an Android phone | [#4](https://github.com/StevenBuglione/wordperch/issues/4), [#253](https://github.com/StevenBuglione/wordperch/issues/253) |
| The TV remote, and changing readers on a real TV | Say so | Someone at the TV | [#5](https://github.com/StevenBuglione/wordperch/issues/5) |
| ARM computers, Firefox outside Linux, Safari on a Mac | Say so | Anyone who has one | [#362](https://github.com/StevenBuglione/wordperch/issues/362) |
| Spanish wasn't checked by a fluent reader | Say so | A Spanish speaker | [#224](https://github.com/StevenBuglione/wordperch/issues/224) |

## If something goes wrong

| What happened | What to do |
| --- | --- |
| An update doesn't start | Nothing. The server goes back by itself after ten minutes at most |
| The new version works badly | `wordperch rollback`, or **Your server › Updates**. What readers wrote since comes along, and the answer names what can't ([going back](platform/server-manager.md#going-back)) |
| Data is damaged or deleted | [Restore from the app](WP-10-OPERATIONS.md#restore-from-the-app) |
| The computer is gone | [Recover on another one](WP-10-OPERATIONS.md#recover-on-a-second-host). This needs a backup and the encryption key, kept somewhere else |
| No admin can sign in | [Make a one-time code](../../deploy/README.md#when-nobody-can-open-your-server) on the server's computer |

## From "not yet" to "go"

1. Someone spends an hour with an iPhone and writes down the result: one book in Page, Focus and Listen, a call, turning the phone, Safari and the Home Screen, then ten minutes with VoiceOver.
2. The owner answers the open questions, says which issues can wait, and makes the release key.
3. #86 repeats the checks on the last commit, also those the full gate doesn't run because they need a real Kavita, Docker and a browser: `tools/verify household`, the same with `--private-ca` and with `--same-origin-replacement`, and `tests/integration/flutter_fresh_kavita.py` ([what each one covers](platform/kavita-component.md#isolated-verification)). This page then gets that commit, its date and a new recommendation.
4. The release PR gets the [notes for readers](first-release-notes.md) as its text, GitHub answers that it would close nothing, and the owner says yes.
5. After the signed files are uploaded, the one-line command installs WordPerch once from GitHub itself.

**For 1.0: put it off.** It also needs a real Android phone, iPad and TV with its remote, screen readers on each, and a signed update on each. Those are the open criteria of [#294](https://github.com/StevenBuglione/wordperch/issues/294), [#253](https://github.com/StevenBuglione/wordperch/issues/253) and [#7](https://github.com/StevenBuglione/wordperch/issues/7).
