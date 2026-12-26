# Accounts and libraries in the reader

[Platform milestones](https://github.com/StevenBuglione/wordperch/issues/87) · [Reader and owner review](https://github.com/StevenBuglione/wordperch/issues/306) · [Identity and recovery](independent-accounts.md)

## Start with a reader

1. Claim the installation using the one-time owner code. Create the first WordPerch account or go to **Administration → Readers and devices → Invite someone**. Send the username and one-time invitation privately. Existing users should follow [Upgrade an existing reader](independent-accounts.md) to keep their original reader ID.
2. Use the site's own reader address in a browser. An HTTPS invitation can be opened with the phone camera or pasted into the installed reader's server field. Check the server address before entering credentials. The fragment prefills the invitation and is cleared in the web reader. It does not sign anyone in, pair a TV or choose a password. Enter the username, choose a password and store the recovery code safely. Treat an unused URL or screenshot as a secret.
3. On an empty server, open Notebook right away. When a library becomes available, choose **Check library access**. The owner can open Administration and add books. Other readers can link only the sources made available to them.
4. A TV shows a pairing code and waits for approval on a personal device. Check the address and device before approving. Keep provider credentials and administration on a personal screen.
5. **Reset password** uses the saved recovery code. Save the replacement. **Sign out everywhere** revokes reader sessions and screen pairings. [Recovery and backup instructions](independent-accounts.md) explain the separate owner recovery path.

## Manage access

- **Owner** · Open **Administration → Libraries**. Choose [a WordPerch folder or a read-only root](folder-library.md), [Kavita](kavita-component.md) or an approved [Stump component](stump-component.md). A new additional remote connection checks an administrator credential during setup. Each reader supplies their own library key. An owner account alone grants no right to read another person's books.
- **Reader** · Open **Settings → Library and server → Your libraries**. Choose the source, then **Connect**. Replace a rejected key for the same upstream account. Disconnecting removes the WordPerch link. Revoke the key separately at the provider when needed. Primary Kavita access is shown only when that server is configured. Removing it takes its books off the reader's shelves and signs nobody out.
- **Permissions** · Select a reader in **Readers and devices** and review access. Check the results with a restricted account. The catalog respects both WordPerch permissions and the upstream account.
- **Files** · Review the upload inbox, file each item into a managed library and run a scan. Read-only sources remain read-only. Inspect the result before editing book details. For background work use **Jobs** to see progress, retry failed jobs and cancel supported tasks.
- **Duplicates** · Order additional sources with the arrows or drag handle. Open **Tidy up** to compare titles, authors and source names. Group matching books, keep them separate or undo an earlier decision. Books WordPerch joined by itself are listed there too, and **Separate** takes a copy out and keeps its file. [Identity rules](library-identity.md) distinguish an edition from a copy.
- **Outages** · Check source availability, connectivity and plugin approval. Retry after restoring access. Replace an expired personal key in **Your libraries**. Pause a source before removing it. Review the separate primary replacement impact before switching installations.

## Privacy and review

The signed-out reader uses [bundled covers and their attribution](../../../apps/flutter/assets/welcome/SOURCES.txt). A fresh installation does not publish covers from its libraries. The owner can explicitly enable the shared sign-in wall in server settings. Anyone who can reach the sign-in page can see that wall. It shows only covers of books that every reader of the server may open. Existing explicit choices survive upgrades.

Build Studio with `tools/dev/flutter-review build`. Use the generated Studio app and its normal query parameters with synthetic data. Start with `?display=phone&scene=signin&state=independent` at 402 × 874.

| Scene | State | What to verify |
| --- | --- | --- |
| signin | independent | Sign in, choose recovery and move between labeled fields. TV offers pairing. |
| home | independent | Open Notebook from a reader with no books. Owner controls stay hidden. |
| home | reconnect | Open Your libraries and choose Reconnect this library. A TV directs the reader to a personal device. |
| adminLibraries | owner | Inspect a paused or unavailable provider, ordering and duplicate decisions. |
| adminReaders | owner | Invite someone and make a new sign-in code for an existing one. Open and dismiss the form. |
| adminJobs | owner | Inspect work in progress, retry and cancellation. |
| home | offline | Review the offline indicator and cached reading with high contrast. |

Repeat on `small`, `landscape`, `pad`, `tablet`, `android`, `slate`, `mini`, `large`, `compact`, `web` and `tv`. Administration and key entry are intentionally absent on TV. Use the keyboard and remote focus tests alongside the captures. Studio exercises real Flutter screens with sample state. It cannot verify a provider credential, platform keychain or physical device.

## Verification

Use [the Rust environment](../../contributing/rust.md) and the isolated integration setup. Build the production client with `tools/dev/flutter-reader`. Run `tools/dev/flutter-review check` for widget, layout, accessibility and interaction coverage. The following scripts take disposable data and run against a local server.

- `tests/integration/flutter_independent_accounts.py` exercises invitation links, a virtual browser authenticator, password recovery, revocation, a reader from before accounts, the admin's one-time code and a refused library key.
- `tests/integration/flutter_library_recovery.py` checks a bad key, connection, revocation and re-link while preserving the reader session.
- `tests/integration/flutter_folder_library.py` covers standalone upload, review, metadata editing, reader permissions and opening a book.
- `tests/integration/unified_library.py` and `tests/integration/wasm_library.py` check copy continuity and the component lifecycle. The two adapter guides cover stock installations.
- `tools/dev/rust-gate conformance` compares disposable servers, including OpenID Connect. `tools/verify upgrade-restore --build` rehearses the newest database migration and recovery with disposable images. Preserve a compatible backup of the database, books, vault key and reader build before a real rollout.
