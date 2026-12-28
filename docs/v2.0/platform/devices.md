# Signed-in devices and administration

[WordPerch accounts](independent-accounts.md) · [Issue #315](https://github.com/StevenBuglione/wordperch/issues/315)

Settings → Devices lists every phone, tablet, browser and TV signed in to a reading account. A reader can rename one, send it a test notification or sign it out. An owner can link that account and open **Your server** without a terminal code.

On a phone, **Connect a phone** on the same page shows the server's address as a code. **Scan QR code** in the app reads it and goes to the sign-in page. The phone's camera opens the web reader. The code holds only the address, so it signs nobody in.

## What the server keeps

`session_device` holds one row for each reader sign-in: a device id, a type, the name the device gave, the name its reader chose, when it signed in and when it was last used. A TV keeps its last use in `display_device`. No address and no location is stored anywhere.

- The app sends `X-WordPerch-Device-Kind` (`phone`, `tablet`, `tv` or `browser`) and a percent-encoded `X-WordPerch-Device-Name`. A browser is named from its User-Agent, such as "Safari on Mac".
- When someone changes servers in the app and the old one doesn't answer, the old one still lists the phone. The app then keeps only the SHA-256 of that sign-in, which can't sign anyone in, and sends it as `X-WordPerch-Left` when it is back at that server. The next sign-in ends the old one if it belongs to the same person, so the phone is listed once. It keeps the name its reader chose, also one chosen while it was away. The same goes for a browser that signs in again. A TV doesn't do this.
- Last use is written at most every five minutes for each sign-in. An in-memory record keeps the other requests from touching the database.
- Sign-ins from before this change stay signed in. They read as "Unknown device" until they are next used.
- An admin sees a name, a type and the last use of someone else's devices. The book open on a TV is told only to its own reader.

## Devices not used lately

On a phone, a device last used more than 90 days ago moves to **Not used lately**, which opens on a tap. So does one with no recorded use or sign-in time, such as a sign-in from before devices were recorded that never came back. The device in your hand and a TV with a book open never move there. Each can be renamed or signed out as before, and **Sign out all of these** asks once for the whole group. WordPerch never removes one by itself. `DeviceGroups` in `lib/domain/device_groups.dart` has the rule.

An Android emulator reports a build name such as `sdk_google_atv64_x86_64`. Lists show **Test device** instead.

## Signing a device out

Signing out one device ends that session, its push registration and its access to administration. The session's verifier stays in `signed_out_session`, so `GET auth/session` can answer `signed_out_remotely` when the device next connects. The app then deletes the saved books and recordings and its administration secret. A reader who signs out on the device itself removes the same. Either way a reading place not yet sent waits there, out of sight, until that reader signs in again. The question before a sign-out on the device says so when the reader chose to keep something. A chapter the app saved by itself goes too, without a mention.

Nothing else removes a kept book. When a sign-in runs out, the server is away or starts again, or the sign-in is missing from a restored backup, the books stay on the device. Nobody else sees them, and the same reader finds them again after signing in. The next person to sign in on that device clears them, and a place not yet sent keeps waiting for its reader. A sign-in at another address counts as another person.

An admin can't delete somebody else's account or sign out somebody else's device. An account closed because a restored backup doesn't hold it counts as a sign-in that ran out. **It isn’t me. Sign it out**, the answer to a request for administration, signs that device out from afar and deletes its books like any other remote sign-out.

If the books can't be deleted, the app keeps the old cookie and tries again at the next start.

**Sign out all other devices** asks for the account password first, so a stolen sign-in can't shut its owner out. `GET me/devices` says whether it is needed in `passwordToSignOutOthers`. A device trusted for administration doesn't need it. Neither does an account without a WordPerch password, because it has nothing to enter. Signing out a single device never asks.

## Several people on one TV

A TV keeps the people who have read on it. **Who's reading?** opens from the name in the side menu. Each person was added once with a code from their own phone, so an admin can't put someone on a TV.

- **One row each.** Every person has a `display_device` row and a display cookie of their own on that TV. A switch uses the other cookie and never asks for a new code. `POST display/turn` begins a turn and `DELETE display/turn` ends one.
- **Ask on this phone first.** The question is on the sheet that adds a TV and on the TV's page in **Settings → Devices**. It starts on when the app lock is on. Without it, anyone at the TV can switch to that person, and the sheet says so.
- **A resting person.** With the question on, the end of a turn moves the row's verifier to `resting`. The TV's cookie then opens nothing until `PUT devices/{id}/turn` brings a yes from a phone signed in to the same account. A question ends six seconds after the TV stops asking. It is kept in memory only.
- **A server out of reach.** The TV writes down whose turn it still has to end before it clears anything. It ends that turn before it asks for any other, so a person who wants to be asked is asked even when the server missed their leaving. Without the server nobody can be switched to.
- **What leaves the TV.** A switch first keeps the place of what is playing, for at most three seconds. It then ends the book or recording with its music and its notification, and builds the app again for the next person. It clears search history, the remembered Home and the pictures in memory. Kept covers have one folder for each person, and taking someone off the TV deletes theirs.

An open app waits on `GET devices/now` even while its reader has no TV. The first one is therefore known at once, wherever it was added, and can ask right away.

The same wait tells an open page that something it shows has changed elsewhere. `changed` in the reply is a mark for the reader's shelf and places, and the reply comes as soon as the mark differs from the one the page knows.

- **Who is told.** A change to a book everyone may see is told to every reader, and one to a private book to its owner alone. An administrator's corrections to authors, series, joined books and libraries are told to everyone. The mark says only that something changed.
- **While books arrive.** Changes the server makes by itself, such as a folder being read or a book being looked up, are told to a reader at most every five seconds. What happened in between is told once those five seconds are over, so the end of a long import is never missed.
- **Without a library.** An account with no library waits in the same way and is told when the first one arrives. The app then opens the library by itself, unless the reader has another page open on top or is still sending a book.

A turn renews the 30 days of that person's sign-in. `TvPeople` in `lib/data/tv_people.dart` has the client rules.

### A reader's AI account on a TV

A TV may use a reader's AI account only because that reader allowed it on their own phone. **Use my AI on this TV** is on the sheet that adds a TV and on the TV's page in **Settings → Devices**.

- **Where it is kept.** `display_device.own_ai`, one value for each person on each TV: 0 is off, 1 is everything, 2 is plans only. `PUT devices/{id}/ai` changes it and only that reader's own sign-in may call it.
- **What it starts as.** On when every AI account the reader has connected is a plan. Off when one is paid by use with an API key, and off when none is connected. A yes from an app too old to ask counts as off. A TV added before the switch existed keeps what it could do.
- **The second switch.** **Also what I pay for by use** appears under the first one only for a reader with such an account. It starts off. When a reader connects their first account that is paid by use, their TVs on 1 become 2 in the same transaction. The plan goes on working there.
- **What counts as paid by use.** An answer from an account with an API key, except a model that costs nothing, and a voice the reader pays for.
- **What off means.** The server answers `403 tv_ai_off`, or `403 tv_ai_by_use_off` when only the paid account is off, before anything is sent. This covers chats, explanations, X-Ray, catch-up, quizzes and a voice the reader pays for. It checks again just before the text leaves. Turning a switch off stops the answers it covers that are running on that TV and drops those that arrive afterwards. The same reader's phone goes on as before, and so does another person on the TV.
- **What the TV says.** "Turn this on from your phone." The TV hears a change at once through `GET display/commands`.
- **What needs no switch.** Answers that are already kept, the dictionary, and a voice the server's owner pays for.

`crates/http/src/api/tv/lent.rs` has the server's rules and `lib/reader/couch/ai_off.dart` the TV's page.

## Work without a request

Phone notifications, automations, lending and AI tools open a reader's library without a sign-in to check. They open the same libraries as the app: the server's Kavita, folders, the reader's own library and any linked server, each only if the reader has it. The age limit, hidden libraries and permissions are the same too. While a library doesn't answer, the last age limit it gave still applies to the others, in the app as well.

A push registration ends when its device signs out, when its sign-in expires, or when the reader is gone or turned off. It also ends when the app hasn't renewed it for 60 days or when 20 deliveries in a row failed. A library that can't be opened just now never ends one. The server waits and tries again.

## A new sign-in

The reader's other devices get an inbox notice and a push message. **It isn't me** signs the new device out. The first sign-in of an account, a repeated sign-in in the same browser and a paired TV aren't announced. These notices ignore quiet hours and the notification topics, but not the switch that turns notifications off for the whole device.

A client that doesn't send the device headers receives the notice with the `admin` kind, because older clients reject unknown kinds.

## Opening Your server

Three things are needed: a reading account with the [Admin role](permissions.md#changing-a-role), a trusted device signed in to that account, and a proof made at that moment.

1. The owner opens administration once with a server code and links the account signed in on that device. Linking needs a second proof, so an administration session someone left open can't link an account by itself. The proof is the account's WordPerch password, or the server code when it was entered on this device in the last five minutes. It links the account and trusts the device. A code links an account only while the server has no admin. After that, an admin gives the role to others.
2. To open it later, the device sends the account password, a passkey confirmation, or its own secret. The secret is random and shown once. The phone keeps it behind its biometrics and the server keeps only a verifier.
3. A success opens administration for one hour. It counts only together with the reader sign-in that opened it, so its cookie alone, or with another sign-in, opens nothing.

### The code as the proof

A reader who has only a Kavita sign-in is asked for a username and password next, and [becomes the admin with a new WordPerch account](#becoming-the-admin-with-a-new-account). The code can also link an account that already exists, for someone who can't give its password.

`POST admin/link` takes `afterCode: true` instead of `password`. When a code is redeemed, the server remembers two things in memory for five minutes: the owner session it created and the reader session that sent the same request.

- Both sessions have to match, so another account, another device or the reader's sign-in alone gains nothing.
- It works once. A second code, five minutes or a server restart ends it. A remembered or older owner session never has it.
- A TV, an API key and a code entered without a reading account signed in don't count.
- If the server had admins when the code was entered, the code only removes the role from all of them, as recovery always has. Linking the new account takes a second code.
- A device that keeps no secret can link this way only if its account has a password. Without either, nothing could open administration later.

`GET me/admin` reports `afterCode` while this is possible and `unclaimed` while no account is linked.

### Becoming the admin with a new account

A reader still signed in through Kavita can get a WordPerch account and become the admin in one step on their phone. `POST me/admin/account` takes a username, a password and whether the phone wants a secret. It needs one of two proofs:

- **An appointment** made on the server computer with `wordperch admin appoint`, which prints no code.
- **The server code**, entered on this device in the last five minutes, with `afterCode: true`.

`wordperch admin appoint` picks the reader when there is only one and that reader's phone when only one is signed in. Otherwise it lists them and changes nothing until it is run again with a reader and, if needed, a phone. It refuses while the server has an admin, or when the reader already has a WordPerch password.

An appointment is a row in `admin_approval` whose ID starts with `appointed-`. It belongs to one sign-in of one reader.

- It lasts one hour and works once. Running the command again replaces it.
- Signing the phone out, linking any account or redeeming a server code ends it. A backup never carries it.
- Another device, another reader, a TV and an API key gain nothing from it.
- `GET me/admin` reports `appointedUntil` to that sign-in only. The phone then shows **Finish your WordPerch account** at the top of Settings.

One transaction adds the account to the existing reader, links it, trusts the phone and ends the appointment. The reply carries the recovery code and the phone's secret, each shown once. A mistyped name or password uses up neither proof.

The phone's sign-in stays the same one and becomes a WordPerch sign-in. Its device name, notifications, downloads and open work stay with it, no second phone appears in the list, and a lost reply doesn't sign the phone out. If Kavita later rejects the reader's key, the phone stays signed in and only the library needs connecting again.

The server audits `admin-appointed`, `admin-account-linked` and `admin-device-trusted`.

### Later and on other devices

Another device signed in as an admin can ask for approval. A trusted device of any admin shows "Is this you?" with the device name, account and time. Approving needs the same proof as opening. A request lasts five minutes, works once and belongs to the session that asked. A refusal holds further requests from that device for 15 minutes.

Rules the server enforces:

- An API key, a plugin, a TV or an account that isn't linked can never open, ask, approve or link.
- Every change checks the request's origin.
- Five wrong proofs lock a device for 15 minutes. All attempts on the server share a rate limit.
- Signing out a device, recovering the password and signing out everywhere end its trust and any administration it has open. [Choosing a new password](independent-accounts.md#choosing-a-new-password) keeps the device it was chosen on and ends the others.
- The same secret can choose a new account password when the old one is forgotten. It shares the lock on wrong proofs above.
- Recovering the installation with a server code removes every admin and every trusted device.
- Making someone a reader ends their trust and their open administration, and leaves the other admins' alone.
- The app lock never counts as a confirmation, whether it was opened with its password or with Face ID.

### With the app lock

Opening **Your server** asks again even when Face ID or a fingerprint opened the app a moment earlier. The phone releases the administration secret only after its own prompt, once for each use. Skipping that prompt would need a second copy of the secret that opens without one.

The prompts that start by themselves wait until the app is unlocked: "Is this you?", a sign-in notice and the first Face ID prompt on **Your server**.

The server code from `wordperch admin recover` ([other installs](../../../deploy/README.md#when-nobody-can-open-your-server) start it differently) remains the last resort.

## Passkeys in the phone app

A passkey works in the browser at the server's HTTPS address. The phone apps don't offer one. iOS needs the server's domain in the app's signed entitlements and fetches the association file through Apple's service. Android needs a public Digital Asset Links file. A self-hosted private address can satisfy neither, so the phone uses its own secret instead.
