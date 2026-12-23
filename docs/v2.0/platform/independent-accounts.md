# WordPerch accounts

[Platform roadmap #87](https://github.com/StevenBuglione/wordperch/issues/87) · [Account milestone #302](https://github.com/StevenBuglione/wordperch/issues/302) · [Library identity](library-identity.md) · [Reader and owner workflow](account-library-review.md) · [Devices and administration](devices.md)

A reader can use WordPerch without a library connection. The installation owner controls admission. A reader account alone never grants administration or access to another person's books. Owner and reader sessions are separate even when the same person holds both.

## First reader

1. Claim the installation with the one-time owner code. On a phone, [setup](household-setup.md#on-a-phone) creates your account next. In a wider browser choose **Create a WordPerch account**. For another reader open **Administration → Readers → Invite a WordPerch reader**. The named invitation expires in an hour and works once. Send its username and code privately.
2. Choose **I have an invitation**. Enter the username, invitation code and a unique password of at least 15 characters. Usernames accept 3–64 ASCII letters, numbers, periods, hyphens and underscores. Case is ignored.
3. Save the recovery code with the username in your password manager. Confirm you saved it. Open Notebook immediately or connect to an available library. A disconnected reader keeps the same personal workspace. Book content requires an active grant.
4. On a supported browser, choose **Passkeys** and confirm the password to add a discoverable passkey. Use the same HTTPS address when returning. Localhost works for development. Installed clients without an associated web origin use the other available methods. TV keeps the pairing flow.

## Existing household

Use a verified backup of the database, originals and installation key. Keep the previous binary and web build together. Rehearse the upgrade on a private copy first. A rollback means restoring the compatible pre-upgrade snapshot alongside those builds. Keep a separate copy of any later changes for reconciliation. Never open the upgraded database with an older server or assume a new credential works after a rollback.

The owner selects **Invite to WordPerch** on the existing reader. The reader signs in the old way, opens **Settings → Add WordPerch sign-in**, and redeems that targeted invitation. A fresh invitation creates a separate reader and cannot merge data. Prove the new login in a second browser and retain the recovery code before changing the old connection.

The reader ID, notes, progress, vault entries and permissions stay with their original owner. The previous Kavita sign-in remains available for an upgraded reader with a valid link. A new reader connecting a library grants access to that library only. Losing the grant invalidates provider sessions. A WordPerch session can still open personal data. Connecting the library again requires a verified credential for the expected upstream identity.

### The person who runs the server

The admin needs no invitation. Run `wordperch admin appoint` on the server computer, then open **Settings → Finish your WordPerch account** on the phone that is signed in with Kavita. Choose a username and password and save the recovery code. The reader keeps the same ID, so notes, progress, reading time, vault entries, AI sign-ins and permissions stay, and the phone can open **Your server**. Entering a code from `wordperch admin recover` leads to the same page. See [Becoming the admin with a new account](devices.md#becoming-the-admin-with-a-new-account).

**Settings → Account** then shows the WordPerch username. Kavita stays under **Library & downloads** as the source of the books.

## Choosing a new password

Every page that makes or changes a password lets the person see it as they type. The next page shows the username, password and recovery code together and can copy each of them. The app never relies on a password manager offering to save them, because a self-hosted address can't be listed in the iPhone app's associated domains.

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

1. **The recovery code.** **Forgot your password?** on the same page, or **Reset password** on the sign-in page.
2. **A code from the admin.** In **Your server → People**, **New sign-in code** makes a code for one reader's username. It works once, for one hour. The reader enters it with a new password under **I have an invitation**, or under **Forgot your password?** on a device that is still signed in, which then stays signed in. The admin never sees or chooses the password. The old password keeps working until the code is used. The audit records `reader-account-reset`.
3. **The server computer.** `wordperch admin password` replaces the admin's password when there is no phone and no recovery code either. It keeps every device signed in.

People never makes a code for the linked admin's own account. `POST /api/v2/admin/account-invitations` answers `admin_account_protected`, so an administration session someone left open can't take over that account.

## Recovery and boundaries

- **Reset password** takes the username, the one-use recovery code and a new password. Save the new code. Recovery expires reader sessions, paired displays and registered passkeys. Sign in again. **Sign out everywhere** expires sessions and pairings without changing credentials.
- If both the password and the recovery code are lost, run `wordperch admin password` on the server computer. It works only for someone who can already run commands and read the database there. It asks for the new password twice without showing it, replaces the recovery code and keeps every device signed in.
- Use the separate installation owner recovery command for lost owner access. This invalidates old owner sessions, the linked admin account, its trusted devices and pending WordPerch invitations. It does not reveal personal recovery codes. On a phone, the code can then [make the account signed in there the admin](devices.md#the-code-as-the-proof). Keep backups secured. There is no email password reset.
- The existing sign-in policy also controls local methods. Link configured OpenID Connect explicitly while signed in. WordPerch accounts require the linked issuer and subject even if an email matches. Pre-existing provider-only accounts retain their configured legacy mapping rules.
- Credentials and invitations travel only to the trusted WordPerch origin. The server persists salted Argon2id password hashes, random token verifiers and WebAuthn public credentials. Password work is bounded and performed outside the database writer. Challenges expire after three minutes, are single-use and require user verification. Registration is tied to the initiating session.

## Reproduce

Use the [Rust development environment](../../contributing/rust.md), the compiled reader and the isolated synthetic fixtures. Run from the task worktree.

```sh
tools/dev/cargo build -p wordperch-server -p wordperch-content-helper
tools/dev/flutter-reader
WORDPERCH_RUST_SERVER="$PWD/target/debug/wordperch" CHROME_BIN="$(command -v chromium)" \
  python3 tests/integration/flutter_independent_accounts.py
```

The browser check uses Playwright and a Chromium virtual authenticator. It exercises the real web client, a new server without Kavita, recovery, revocation, and an existing synthetic reader disconnecting and reconnecting. It does not qualify device keychains. See [Studio](../../contributing/studio.md) for disposable review data.
