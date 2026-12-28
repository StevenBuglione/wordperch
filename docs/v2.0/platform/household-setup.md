# Household setup

Issue #76 takes a new household from an empty server to the first open book in one sequence. The owner can do all of it from the phone app ([#317](https://github.com/StevenBuglione/wordperch/issues/317)) or in a browser. Both read and write the same progress on the server, so setup can start on one and finish on the other. TVs never do the owner's steps.

This page starts once a server runs. [The server manager](server-manager.md) covers installing one, and prints the same link with a QR code.

## The setup code

When a server that nobody owns starts, it writes a setup link and code to its log:

- The link is `<address>/reader/#/setup?code=<code>`, using the last configured public origin. The phone app accepts the pasted link as the server's address and as the code. A browser opens it, fills in the code and removes it from the address bar.
- On a server with no HTTPS address, the message says to open the link in a browser on that computer, because the phone app connects only over HTTPS.
- The code is the same kind `wordperch admin claim` makes: it works once, for 15 minutes, and stops after ten wrong guesses. The server stores only its verifier.
- If a code made earlier still works, starting the server leaves it alone and prints no new one. An expired or used-up code is replaced. A server with an owner prints nothing.
- Restart the server or run `wordperch admin claim` for another code. `admin claim` always replaces the current one. [The command depends on the install](../../../deploy/README.md#when-nobody-can-open-your-server). `GET /api/v2/setup/status` names it in `codeCommand`, so signed-out pages can show it. The value is absent when neither the manager (`WORDPERCH_MANAGED`), the start script (`WORDPERCH_LAUNCHER`) nor a container started the server, and the app then lists all three.

Anyone who can read the server's log during those 15 minutes can claim an unowned server. They could already run `wordperch admin claim`, so keep the log as private as the host.

## The encryption key

The installation key protects saved sign-ins, such as Kavita and AI accounts. A new server makes it at its first start, before anyone can sign in, so setup needs no command.

- **Where.** At `WORDPERCH_KEY_FILE`, or `library.tink` in the state folder if that isn't set. WordPerch doesn't create missing folders, so an unmounted volume can't get a stray key.
- **When.** Only if nothing exists at that path and the database holds nothing sealed with a key. Any existing file is left alone, even a damaged one. An installation that already has its key sees no change.
- **How.** The key is written to a private temporary file (mode 0600), checked, then linked into place, which never replaces a file. The check and the write hold the database's write lock, so servers that start together share one key.
- **A lost key.** If the file is missing but the database holds sealed data, WordPerch logs that the key is missing and never makes another. The server still runs without its libraries. Put the original file back and restart.
- **After a restore from [backup storage](backup-storage.md).** The old server's key is added to the file as one more key that can open things. The file is replaced in one step.
- **A place it can't write.** The log names the path and the reason. The server still starts, so the owner can sign in and see what's wrong.

The owner's setup progress carries `key`: `ready`, `unavailable` or `lost`. **Find your books** on a phone explains the last two in plain words.

If the original key is gone for good, `wordperch admin init-key` makes a new one on purpose. Books and notes stay, but everyone links their accounts again. The command never replaces an existing file.

`crates/store/src/sealed.rs` lists every column the key seals. A test fails when a migration adds a binary column that isn't listed as sealed or not. A sealed value stored as text has to be added by hand.

## On a phone

**Set up your server** lists four steps with a check mark on each finished one. **Continue** opens the next step, and **Finish later** leaves without losing anything.

1. **Become the owner.** Paste the code or the link. Then create the account you'll read with and save its recovery code. The phone is signed in to both.
2. **Find your books.** Add book files from the phone, use a folder on the server or connect Kavita. Then see how many books were found and some of their titles. Files from the phone go to the server's own library, which setup creates as **Books** the first time.
3. **Connect an AI.** Optional. `connectAi` in `apps/flutter/lib/reader/setup/connect_ai.dart` is the one place this step opens from.
4. **Invite people.** Optional. Enter a name, then share the link or show its QR code. The person chooses a password for a WordPerch account of their own, and connects a library afterwards.

After **Finish later**, a new owner without books sees **Continue setup** on the empty library page. **Finish setting up** also appears in Administration, called **Your server** on a phone. An owner who hasn't made a reading account returns to setup when the app opens. `SetupPlan` in `apps/flutter/lib/domain/setup_plan.dart` decides which step is next.

Installed apps on tablets use the phone layout for now. A browser wider than a phone keeps the five-step wizard below.

## In a wider browser

A server with no owner opens on a welcome page. Setup then has five steps:

1. **Owner.** The browser claims the server with the one-time setup code. This step can't be skipped, so the code still protects ownership.
2. **Library.** The owner connects Kavita with its address and an Auth Key. Other kinds of library are added later in **Your server → Libraries**.
3. **Preview.** The server shows the libraries, the number of books and up to six titles found when the library was connected. An empty library says what to try in Kavita and offers **Check again**.
4. **Invite.** Enter a username to make a one-time invitation, as a link and a QR code. The person makes a WordPerch account with it.
5. **Read.** Opens the library, or the sign-in page if nobody is signed in to read.

Every step after Owner has **Skip for now**. The server keeps setup's progress in `server_setting`, so setup resumes at the first step left after a reload or on another browser. While Library is skipped, Preview, Invite and Read wait as skipped with it. **Your server** shows **Finish setting up** until every step is done or the owner chooses **I'm done**. Connecting an AI is optional, so it never keeps that card up.

## Done rules

The server works out each step from durable state rather than from what the browser reports:

| Step | Done when |
| --- | --- |
| Owner | always, once the owner is signed in |
| Library | Kavita is connected, or the server has any other library |
| Preview | the owner continued past it with a library connected |
| AI | a reader has a linked AI account |
| Invite | an invitation exists or a second reader has signed in |
| Read | any reader has opened a book |

`GET /api/v2/admin/setup` returns the progress. `POST /api/v2/admin/setup` takes `skip`, `resume` and `dismiss`, and `done` for Preview only. Both are owner-only. The AI step is reported as `ai` beside `steps`, so apps that know five steps still work.

## Reading as the owner

Setup makes the owner's own WordPerch account before it asks for a library. When the Library step connects Kavita, the app connects the owner's reader with the same key. If that fails, the reader can connect in **Settings → Library & downloads**.

## Errors

The Library step puts each Kavita failure into plain words with what to try next: nothing answering at the address, something that isn't Kavita, a name the server can't find, an untrusted certificate, a Kavita that is too old, and a refused Auth Key. The address stays in the field after an error. The key is cleared only when Kavita refused it. Error messages never contain the key.

## The second reader

Issue #196 covers a reader after the owner. They open the invitation link, make a WordPerch account, connect their own Kavita account and land on their own Home. The conformance suite's admission scenarios (`crates/conformance/src/suite/admission.rs`) cover invitations and the second reader's sign-in. `tests/integration/flutter_setup.py` drives the phone setup and the browser wizard on unclaimed, disposable installations. Signing in again needs no invitation and is the same reader.

When something stops them, the reader is told which case it is:

- **The code doesn't work.** It expired, was already used, was mistyped or belongs to another username. The reader is asked to check both or ask for a new one. The answer is the same for all four, so it tells a stranger nothing.
- **No library shared yet.** The reader connected Kavita, but their account there can't see any library on this server. Home says so, names the account and offers **Check again**. An empty library still says "No books yet".

None of these answers names an account or repeats a key.

## TVs

A TV that connects to a server with no owner or no library shows **Finish setting up on the web**, with the setup address and a QR code that opens it. **Check again** connects once setup is done. The TV then shows its pairing code.

The TV drops a code it no longer shows. That happens on **New code**, on **Use a different server** and on leaving the screen. A phone holding the old code is told no TV is waiting with it. If the TV loses the answer after a phone approves, it asks again with the same code and gets the same TV back with a new credential. It never creates a second TV. A TV that was removed or signed out can't come back that way. The conformance suite's pairing scenarios (`suite/pairing.rs`) cover the handoff.

## Measured

On December 14, 2026, a walk from an empty server to a book open in the reader, with a stand-in Kavita, took 14 taps and filled fields on the phone, phone landscape, tablet and web, under the target of 15. No test checks the count yet.
