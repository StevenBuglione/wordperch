# Locking the phone app

Decision record for [#321](https://github.com/StevenBuglione/wordperch/issues/321). Someone who hands over an unlocked phone, or leaves it on a table, can keep WordPerch closed with its own password, Face ID, Touch ID or a fingerprint.

## What it protects

The lock is a privacy cover. It stops a person holding the unlocked phone from opening WordPerch. It doesn't encrypt saved books, notes or settings, which rely on the phone's own storage encryption and passcode. It doesn't change the account, its password or anything on the server.

Some things stay visible outside the app:

- News notifications can show their text on the phone. Tapping one waits until the app is unlocked.
- While something plays, the phone's lock screen and media controls show its title and cover, and they keep working.

## Decision

- **Off until chosen.** Settings → Account → **App lock** turns it on after a password is typed twice. A password has at least six characters. Six digits on a number pad is the default, and **Use a longer password** accepts any text.
- **One lock for each phone.** Every account and server on the phone shares it.
- **When it locks.** A new start is always locked. **Always ask** locks as soon as the app is left. With it off, the app locks after five minutes away, measured by the phone's running time so changing the clock has no effect. Time that can't be read locks.
- **Face ID and fingerprints.** They are offered when the phone has them set up, and the password always works. The prompt starts once by itself. After a refusal it waits for a tap, or for the next real absence. Adding a face or fingerprint to the phone turns this off until the password is entered and it's turned on again. Android needs version 11 or newer and a sensor the system rates as strong.
- **Wrong passwords.** The first two cost nothing. The next waits are 5, 15 and 30 seconds, then 1, 5 and 15 minutes, then an hour each time. An attempt is saved before it's checked, so closing the app doesn't avoid it. Restarting the phone starts the current wait again.
- **Changes.** Turning the lock off, or changing any part of it, asks for the password or Face ID first.
- **Forgot password?** After a confirmation that names any notes, notebook pages, chat messages, cards or reading places not yet sent, WordPerch signs out and removes the lock, saved books and reading settings from this phone. The server's address stays filled in for the next sign-in. Without a connection the phone still forgets its session, but the server keeps it until it expires or someone uses **Sign out everywhere**.

## How it works

- **The password** is never stored, sent or logged. The phone's secure storage holds a random salt and the result of PBKDF2-HMAC-SHA256 with 600,000 rounds, worked out by the system's own library away from the interface. The number of rounds is stored with it.
- **Face ID and fingerprints** release a random secret from the Keychain or Android Keystore, and its hash is compared with the saved one. A "yes" alone doesn't open the app.
- **If the saved lock can't be read or is damaged,** the app stays covered. Forgot password still works.
- **The cover** sits above every page and dialog. After a cold start the app isn't built until it's unlocked. When it locks later, the app stays in memory, so listening, a conversation and an unfinished note continue, but it isn't drawn and can't take focus or be read by VoiceOver or TalkBack.
- **The app switcher** shows a plain cover. On Android 12 and older this also blocks screenshots and screen recordings of WordPerch while the lock is on. Android 13 and newer, and iPhone, still allow them.
- **Spotlight** lists no WordPerch books on an iPhone while the lock is on.

The rules are in [the lock's domain model](../../../apps/flutter/lib/domain/app_lock.dart), storage in [the keeper](../../../apps/flutter/lib/data/app_lock.dart) and the screens in [the lock folder](../../../apps/flutter/lib/reader/lock). The bridge in [biometrics.dart](../../../apps/flutter/lib/data/biometrics.dart) is shared with other features.

## Checks

`tests/integration/flutter_app_lock.py` walks through the lock on an Android emulator with a fingerprint, a throwaway server and made-up books. It passed on December 27, 2026, on Android 16 with the app from 7c62f132d. That run was on another computer than the one the test usually starts its emulator on, because the emulator program itself crashes there. The crash is ours to solve and has nothing to do with the app.

- Without a fingerprint on the phone, none is offered. With one, it can be turned on after the password and a touch.
- A new start asks once. Another finger is refused. After **Cancel** nothing asks again by itself, and the password opens the app.
- A tapped notification stays behind the lock, whether the app was running or not. The Inbox opens after unlocking. While locked, a screen reader finds nothing but the lock and Android's own question.
- The app switcher shows one plain colour.
- A recording plays on while the app is locked, and a headset's pause and play work.
- A call that was answered while the app asked, and one after **Cancel**, led to one new question on return and no more.

The Android app has no links or shortcuts that open a page in it. Its two entrances are its icon and its notifications. The iPhone app also has books in Spotlight, which are taken out while the lock is on, and the shortcut **Continue Reading** for Siri and Shortcuts.

`tests/integration/flutter_app_lock_apple.py` walks through the lock in an iPhone 17 simulator with Face ID. It passed on December 27, 2026, on iOS 27.2 with the app from 3c4811a3e. The app was a copy that lets the test read and press what VoiceOver could. A simulator's Keychain hands out the kept secret without asking for a face, so the copy asks before it reads the secret.

- Face ID can be turned on after the password. A new start asks once and shows nothing of the book meanwhile. The right face opens the app and another one doesn't.
- iOS's picture for the app switcher is a single colour.
- A book from Spotlight and the shortcut were opened while the app was locked. Both stayed behind the lock and went on after it. The copy opened them from inside, because nothing outside a simulator can press them. The test doesn't check that Spotlight's list is empty.

The test can't press **Cancel** on Face ID's question, tap a notification, take a call or use a headset in a simulator, so those were tried on Android only. A simulator that has just started can take more than five seconds to show Face ID, and iOS then gives up. The test asks again. Face ID stays off then, without a message, and the password works.

## Limits

The lock is for phones. Tablets, the web and TV don't show it. No real face, finger or call has been tried yet, and that the Keychain itself refuses the secret without the right face shows only on a real iPhone.
