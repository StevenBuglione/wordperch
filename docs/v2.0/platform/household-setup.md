# Household setup

Issue #76 takes a new household from an empty server to the first open book in one sequence in the browser. Setup is a web task. Phones and TVs never do the owner's steps.

## The sequence

A server with no owner opens on a welcome page. Setup then has five steps:

1. **Owner.** The browser claims the server with the one-time code that `wordperch admin claim` prints on the host. This step can't be skipped, so the host code still protects ownership.
2. **Library.** The owner connects Kavita with its address and an Auth Key. Other kinds of library link to **Admin → Libraries**, where each kind has its own form.
3. **Preview.** The server shows the libraries, the number of books and up to six titles found when the library was connected. An empty library says what to try in Kavita and offers **Check again**.
4. **Invite.** Each Kavita username gets a one-time invitation as a link, a code and a QR code.
5. **Read.** The owner opens their first book. The page still holds the Auth Key the owner connected with, so **Start reading** signs them in without asking again.

Every step after Owner has **Skip for now**. The server keeps setup's progress in `server_setting`, so setup resumes at the first step left after a reload or on another browser. While Library is skipped, Preview, Invite and Read wait as skipped with it. Server admin's overview shows **Finish setting up** until every step is done or the owner chooses **I'm done**.

## Done rules

The server works out each step from durable state rather than from what the browser reports:

| Step | Done when |
| --- | --- |
| Owner | always, once the owner is signed in |
| Library | a library connection is active |
| Preview | the owner continued past it with a library connected |
| Invite | an invitation exists or a second reader has signed in |
| Read | any reader has opened a book |

`GET /api/v2/admin/setup` returns the progress. `POST /api/v2/admin/setup` takes `skip`, `resume` and `dismiss`, and `done` for Preview only. Both are owner-only.

## Reading as the owner

Reader admission stays closed unless `WORDPERCH_ALLOW_READER_ADMISSION` is set. A sign-in from a browser that holds the owner session may admit its Kavita account anyway. This grants nothing new, because the owner can already invite any account.

## Errors

The Library step puts each Kavita failure into plain words with what to try next: nothing answering at the address, something that isn't Kavita, a name the server can't find, an untrusted certificate, a Kavita that is too old, and a refused Auth Key. The address stays in the field after an error. The key is cleared only when Kavita refused it. Error messages never contain the key.

## Phones and TVs

A device that connects to a server with no owner or no library shows **Finish setting up on the web**, with the setup address and a QR code that opens it. **Check again** connects once setup is done.

## Measured

The render harness walks from an empty server to a book open in the reader with a stand-in Kavita, counting every tap and every field filled. It took 14 on the phone, phone landscape, tablet and web frames, under the target of 15. The `setup-walk` scene fails if the count reaches 15.
