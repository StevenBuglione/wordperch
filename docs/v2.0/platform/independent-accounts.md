# WordPerch accounts

[Platform roadmap #87](https://github.com/StevenBuglione/wordperch/issues/87) · [Account milestone #302](https://github.com/StevenBuglione/wordperch/issues/302) · [Library identity](library-identity.md) · [Reader and owner workflow](account-library-review.md) · [Devices and administration](devices.md)

A WordPerch account is the only way to sign in: a username and password, a passkey, or an outside identity the reader linked while signed in. A library is connected afterwards, from inside, and never signs anyone in. The installation owner decides who gets an account. A reader account alone never grants administration or access to another person's books. Owner and reader sessions are separate even when the same person holds both.

## Every way in

These are all the ways a reader session can be opened or kept. `crates/architecture/tests/sessions.rs` reads this table and compares it with the code, so a new way in fails the build until it has a row here.

| Route | What opens it | In `crates/accounts` | In `crates/http` |
| --- | --- | --- | --- |
| `POST /api/v2/auth/wordperch` | The username and password | `local::login` | `local::execute` |
| `POST /api/v2/auth/enroll` | The admin's one-time code, then a new password | `local::enrollment::enroll` | `local::execute` |
| `POST /api/v2/auth/passkeys/authenticate` | A passkey the account registered | `passkeys::authenticate` | `local::passkey` |
| `GET /api/v2/auth/oidc/callback` | An outside identity the reader linked while signed in | `outside::open` | `oidc::opened`, `oidc::callback` |
| `POST /api/v2/me/account` | The session already open here, from before accounts. It is kept | `local::enrollment::open` | `local::finish` |
| `POST /api/v2/me/admin/account` | The same, for the person who runs the server | `local::enrollment::open` | `admin_access::account` |

One function, `local::open_session`, writes a reader session, and it marks each one as opened by a WordPerch account. A session without that mark is from before. It becomes one of the account's sessions when its reader makes an account, or at the first start after an update if they already had one.

These don't open a reader session:

- **A library.** Connecting Kavita checks the account on Kavita and adds it to the reader who is signed in. It never makes a reader and never signs anyone in. Another reader's library account is refused with `library_account_in_use`.
- **A paired TV** has a display session of its own, approved by a signed-in reader. See [Devices](devices.md).
- **Reader API keys and reading-app passwords** open what they were made for, in other programs. They don't open the app.
- **The owner's code** opens the server, not a reader. See [the server computer](#the-person-who-runs-the-server).

`POST auth/kavita` answers HTTP 410 with `not_in_this_app`, which every older app shows as “Do this on your server’s web page.” There the person uses a code from the admin. The other ways to sign in before this answer HTTP 410 with `app_update_required`: `POST admin/reader-invitations`, `PUT admin/sign-in/password` and `PUT admin/readers/{id}/sign-in`. An older app reads `auth/methods`. While anyone active has no username, it says `kavita: true`, so that app still offers the Kavita form, whose answer is the sentence above. Once everyone has one, it says `kavita: false` and the app shows only its WordPerch form. No library sign-in opens a session either way. `tools/release/household` says how many people have no username before an update, and **Your server → Readers** says it afterwards.

## First reader

1. Claim the installation with the one-time owner code. [Setup](household-setup.md#on-a-phone) makes your account next, then offers to connect a library. For another reader open **Your server → Readers → Invite someone**. The invitation expires in an hour and works once. Send its username and code privately.
2. Choose **I have an invitation**. Enter the username, the code and a unique password of at least 15 characters. Usernames accept 3–64 ASCII letters, numbers, periods, hyphens and underscores. Case is ignored.
3. Save the recovery code with the username in your password manager. Notebook opens at once. A reader without a library keeps the same personal workspace. Book content needs a connected library.
4. On a supported browser, choose **Passkeys** and confirm the password to add a discoverable passkey. Use the same HTTPS address when returning. Localhost works for development. Installed clients without an associated web origin use the other methods. TV keeps the pairing flow.

## Connecting a library

**Settings → Library & downloads** is the one place to connect, reconnect or remove Kavita. It takes the Kavita username and password, or an Auth Key. The server trades a password for the key, keeps the key encrypted and forgets the password. If Kavita stops accepting the key, or the reader removes it, or the admin replaces the library server, the reader stays signed in and TVs stay paired. The books are unavailable until the library is connected again.

## A household from before

Use a verified backup of the database, originals and installation key. Keep the previous binary and web build together. Rehearse the upgrade on a private copy first. A rollback means restoring the compatible pre-upgrade snapshot alongside those builds. Keep a separate copy of any later changes for reconciliation. Never open the upgraded database with an older server or assume a new credential works after a rollback.

A reader who signed in with Kavita, or only with an identity provider, moves across in one of two ways:

- **Still signed in.** The app asks for a username and password when it opens, and again from the top of Settings. No invitation is needed. The reader ID, notes, progress, vault entries, permissions and paired TVs stay, and so does this sign-in.
- **Signed out.** The admin opens the reader under **Your server → Readers** and makes a one-time code. It opens that reader only, once, within an hour.

When the first username is chosen, the reader's other devices stay signed in, and **Devices** signs any of them out. A session opened by a different outside identity ends, because that link may have been made by matching an email. Changing or resetting a password still signs the others out. Someone who already had an account before the update stays signed in on every device: the server's first start marks those sessions as theirs, and an app from before the update goes on working with them. An outside identity stays linked only if it opened the session that made the account. Any other earlier link could have been made by matching an email, so it goes and can be linked again.

### The person who runs the server

The admin needs no invitation. If a phone is still signed in, run `wordperch admin appoint` on the server computer, then finish the account on that phone. See [Becoming the admin with a new account](devices.md#becoming-the-admin-with-a-new-account).

With nothing but the server computer, run `wordperch admin recover` ([other installs](../../../deploy/README.md#when-nobody-can-open-your-server) start it differently) and enter the code on the app's sign-in page. It opens the server. Choose your own reader under **Readers**, make a one-time code and use it to sign in. This works with every password, passkey, phone and library lost.

**Settings → Account** then shows the WordPerch username.

## Choosing a new password

Every page that makes or changes a password lets the person see it as they type. The next page shows the username, password and recovery code together and can copy each of them. The app never relies on a password manager offering to save them, because a self-hosted address can't be listed in the iPhone app's associated domains.

What a password manager is given is still kept right, in the app and in the browser:

- The username goes with every password: on the sign-in page, when an account is made, and when a new password is chosen, where the username is shown but can't be edited.
- Saving is offered once, after the server has accepted the password. A refused password, or leaving the page, offers nothing.
- An invitation, setup or recovery code is never part of it.
- In the iPhone app, the current password is left out when a new one is chosen. iOS asks nothing when it is given two passwords. Browsers get both.

`flutter_saved_passwords.py` checks the browser's side in Chromium and WebKit, and `saved_passwords_test.dart` the app's. Whether iOS or another password manager then shows its question can only be seen on a real iPhone.

**Settings → Account → Password** chooses a new password with one of two proofs:

| Who | Proof |
| --- | --- |
| The admin, on a phone that opens **Your server** with Face ID or a fingerprint | The phone's own secret, released by its prompt. The old password isn't needed. |
| Anyone signed in | Their current password |

`POST /api/v2/me/password` takes `newPassword` with either `deviceSecret` or `password`. One transaction:

- replaces the password and the recovery code
- removes the account's passkeys and any code the admin made for it that hasn't been used
- signs out the reader's other devices and paired TVs

The device it was chosen on stays signed in and keeps its trust and its secret. The page says all this before the person continues.

It refuses an untrusted device that sends a secret, a TV, an API key, an expired session and anyone signed out. Five wrong proofs lock that sign-in for 15 minutes, and all attempts on the server share a rate limit. The audit records `account-password-changed` and `account-password-refused` with the time only. The count for current passwords is kept in memory, so a restart clears it.

### When the old password is forgotten

1. **The recovery code.** **Forgot your password?** on the same page, or **Can’t sign in?** → **Reset your password** on the sign-in page.
2. **A code from the admin.** In **Your server → People**, **New sign-in code** makes a code for one reader's username. It works once, for one hour. The reader enters it with a new password under **Can’t sign in?** → **Use a code from the admin**, or under **Forgot your password?** on a device that is still signed in, which then stays signed in. The admin never sees or chooses the password. The old password keeps working until the code is used. The audit records `reader-account-reset`.
3. **The server computer.** `wordperch admin password` replaces the admin's password when there is no phone and no recovery code either. It keeps every device signed in.

People never makes a code for an admin's account. `POST /api/v2/admin/account-invitations` answers `admin_account_protected`, so an administration session someone left open can't take over that account by itself. While there is more than one admin, one of them can [make another a reader](permissions.md#changing-a-role) first, and then make a code like for any reader.

## Recovery and boundaries

- **Reset password** takes the username, the one-use recovery code and a new password. Save the new code. Recovery expires reader sessions, paired displays and registered passkeys. Sign in again. **Sign out everywhere** expires sessions and pairings without changing credentials.
- If both the password and the recovery code are lost, run `wordperch admin password` on the server computer. It works only for someone who can already run commands and read the database there. It asks for the new password twice without showing it, replaces the recovery code and keeps every device signed in.
- Use the separate installation owner recovery command for lost owner access. This invalidates old owner sessions, removes the role from every admin, and ends their trusted devices and pending invitations. It does not reveal personal recovery codes. On a phone, the code can then [make the account signed in there the admin](devices.md#the-code-as-the-proof). Keep backups secured. There is no email password reset.
- Credentials and invitations travel only to the trusted WordPerch origin. The server persists salted Argon2id password hashes, random token verifiers and WebAuthn public credentials. Password work is bounded and performed outside the database writer. Challenges expire after three minutes, are single-use and require user verification. Registration is tied to the initiating session.
- A restored backup signs everyone out of sessions the backup can't vouch for. A backup from before accounts brings readers back without one, and the admin's one-time code lets each of them in.

## Outside identities

The admin can set up one OpenID Connect provider. Its name then appears on the sign-in page under the WordPerch fields. An identity opens only the account it was linked to, by issuer and subject. It never makes a reader, never matches an email, name or group, and never opens the server, whatever group it carries. The groups still set a linked reader's permissions. Unlinking is always possible while a password or passkey remains, and an account keeps its recovery code whatever happens to the provider.

`OutsideIdentity` in `crates/accounts-api/src/outside.rs` is the boundary: it links, opens, reports and unlinks an identity someone else has verified, and knows nothing about how. `crates/accounts/src/local/ways.rs` holds which ways an account has and whether one can be removed. An invitation is redeemed apart from the proof that finishes it. That leaves room for accounts that begin with an outside identity ([#335](https://github.com/StevenBuglione/wordperch/issues/335)). `reader_account.password_hash` is `NOT NULL` today, so an account without a password needs that table rebuilt in a migration.

## Reproduce

Use the [Rust development environment](../../contributing/rust.md), the compiled reader and the isolated synthetic fixtures. Run from the task worktree.

```sh
tools/dev/cargo build -p wordperch-server -p wordperch-content-helper
tools/dev/flutter-reader
WORDPERCH_RUST_SERVER="$PWD/target/debug/wordperch" CHROME_BIN="$(command -v chromium)" \
  python3 tests/integration/flutter_independent_accounts.py
```

The browser check uses Playwright and a Chromium virtual authenticator. It exercises the real web client, a new server without Kavita, recovery, revocation, and a reader from before accounts who makes one, disconnects the library and connects it again. It does not qualify device keychains. See [Studio](../../contributing/studio.md) for disposable review data.
