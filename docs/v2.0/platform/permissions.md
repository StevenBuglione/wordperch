# Roles and permissions

[Platform roadmap #87](https://github.com/StevenBuglione/wordperch/issues/87) · [Roles #341](https://github.com/StevenBuglione/wordperch/issues/341) · [WordPerch accounts](independent-accounts.md) · [Devices and administration](devices.md)

One person has one account, one sign-in and one role. A **Reader** reads. An **Admin** is a reader who can also manage the server. Opening administration confirms that the person holding the phone is still that admin. It never makes them someone else and never takes a reader's access away.

There is no policy editor. Your server → Readers shows Admin or Reader next to the switches a person already has.

## The question every request asks

One function answers "may this person do this to this": `Permissions::allows` in `crates/permissions-api`. `crates/permissions` implements it with [Cedar](https://www.cedarpolicy.com/), embedded in the server. Cedar's types stay inside that crate.

| Part | What it is |
| --- | --- |
| Who | `SignedIn`: the person with their role, switches and libraries, how they signed in, and whether administration is open. The person is missing only for the server's own code and the server's own API keys |
| Permission | One of the names below |
| Of | The server, a person whose data it is, or a library |
| Scope | The API key scope the operation is open to, if any |

Everything not allowed by a policy is refused. So is a question Cedar can't evaluate.

## Permissions

| Permission | Reader | Admin, closed | Admin, open | Turned off by |
| --- | --- | --- | --- | --- |
| `ReadLibrary` | yes | yes | yes | the libraries a person sees |
| `ReadOwn`, `ChangeOwn` | own only | own only | own only | |
| `ManageAccount` | own only | own only | own only | |
| `UsePlugins` | yes | yes | yes | |
| `Download` | yes | yes | yes | Download |
| `Upload` | yes | yes | yes | Upload |
| `EditDetails` | yes | yes | yes | Edit book details |
| `ShareBooks` | yes | yes | yes | Upload or Edit book details, for a reader. An admin always may |
| `UseAi` | yes | yes | yes | Use AI |
| `OpenAdministration` | no | yes | yes | |
| `ManagePeople`, `ManageLibraries`, `ManageServer` | no | no | yes | |

`own only` holds for admins too: notes, chats, progress and private books belong to the person who made them.

A test in `crates/permissions-api/src/contract.rs` writes this table out for every role, every way of signing in and every switch.

## How each caller feeds the decision

| Caller | What it is to the policies |
| --- | --- |
| The app | A person. The role comes from `admin_account`, the switches from `reader_permission`, both read again for each request |
| Open administration | `Confirmed`, for an admin whose administration session was opened from the reader session making the request and hasn't expired. A session opened from another sign-in counts for nothing |
| The code from the server computer | `ServerCode`. It manages the server, with or without a person signed in. It reads nobody's data |
| A paired TV | The person, through a TV: reading, their own things, plugins and AI. Never the account and never administration |
| A reader's API key | The person, through a key. The operation must be open to one of the key's scopes |
| The server's API key | No person. Only operations open to the `admin` scope |
| A reading app (OPDS) | The person, through a reading app: `ReadLibrary` and `Download` |
| An MCP client or an AI turn | The person, through an agent: `UseAi`. What a tool reads is then limited by the rules for that tool |
| A plugin endpoint or view | `UsePlugins`. One the plugin declares for admins needs `ManageServer` as well. The plugin is told the person's reader ID and whether administration is open |

## Declaring a permission

Each operation in `crates/contract/src/operations` says what it needs:

```rust
needs: Needs::Permission(Permission::ManageAccount),
needs: Needs::Scoped(Permission::ReadLibrary, Scope::LibraryRead),
```

The second form is also open to an API key with that scope. `Needs::Nobody("...")` gives the reason an operation is open to someone who isn't signed in, and a test lists all of those. The field has no default, so an operation that says neither doesn't compile. WebSockets have the same field. `Api::serve` finds the operation for the request, asks once and refuses before the handler runs. A request that reaches a handler without a declared operation is refused and logged.

Three downloads also work from a one-use link: a book's original file, a reader's export and a highlights export. The app asks for the link while signed in, and the browser or share sheet then opens it without a sign-in. These are declared with `Needs::Ticketed`. A request without a ticket is decided like any other. One that carries a ticket goes to the handler, which spends the ticket or answers 401. A ticket works once, for five minutes, only for the person and the file it was made for, and never together with an API key. A test requires every operation with a `ticket` parameter to be declared this way, and no others.

The check comes before the request is read, so someone who may not make a request learns nothing about what was wrong with it. A refusal still counts towards the limit on attempts. The rest of a refused upload is still received, up to 64 MB, so the sender gets the answer instead of a broken connection.

| Refused | Answer |
| --- | --- |
| Nobody is signed in | 401 `sign_in_required` |
| The reader is signed in to WordPerch, but has no library yet, or none they may see | 409 `no_library`. A note, bookmark or card review sent then gets `reader_unavailable`, which every version of the app takes as "keep it and send it later" |
| The library refused the reader's key | 401 `upstream_key_rejected` for every request, for a TV and for work the server does by itself, until the reader links the library again or removes the link. While another library of theirs still answers, requests go on with that one, and Home names the refused one in `linkAgain`. A request about a book that the refused link had shown the reader still gets `upstream_key_rejected`, never `book_not_found`. What an app sends from its queue [gets `reader_unavailable`](offline.md#when-something-waiting-may-leave-the-queue) |
| Administration isn't open, or was opened from another sign-in | 403 `owner_required`. The app then asks the admin to confirm |
| An API key without the scope | 403 `api_key_scope` |
| A switch is off, or it isn't theirs | 403 `permission_denied` |

Many requests check once more, just before they answer or save, that the reader may still have the book. The end of a sign-in and the loss of a library are different things there. `Reader::require_current` in `crates/accounts` first asks whether the sign-in would still be let in, and only then what became of the library: the key was refused (`upstream_key_rejected`), the library was linked again in the meantime (`upstream_unavailable`, so the app tries again) or there is none any more (`no_library`). Only the end of the sign-in itself is `sign_in_required`.

Letting a request in takes several statements: the session, the library, and the reader's link to it. Each sees the database as it is at that moment, so a refused key can land between two of them. When one of them finds nothing, it looks again inside one short read transaction (`at_one_moment` in `crates/accounts/src/reader.rs`) and answers from that. A request that finds everything pays nothing for this. `crates/accounts/src/reader/tests.rs` lands a refusal, a new link, a removed library and a sign-out before every single statement.

A handler that shows more to an admin asks the same function through `access::of(parts)?.may(...)`. `crates/architecture/tests/permissions.rs` rejects reading the administration cookie or an administration session anywhere else. It also rejects a handler that looks at the person's role, `access.rs` included. Something an admin sees or gets without opening administration asks for `OpenAdministration`. Only the page that changes a role and the notice about it name one.

`crates/http/src/api/mcp/tests/every_operation.rs` makes every declared request as a reader, as the same person as an admin with administration open and closed, with administration that expired, was revoked or belongs to another sign-in, with the server code, from a TV and with each kind of key. Its other files ask for another person's notes, chats, shelves, progress and keys as an admin with administration open, and try the voice socket and a reading app.

A live call and a running answer ask again every second, so turning AI off for the reader ends both. Signing the device out ends the call and what the device still receives, and the answer goes on for the reader's other devices. See [Turn an account or a task off](../intelligence/support.md#turn-an-account-or-a-task-off).

## Changing a role

An admin changes a role on a person's card in Your server → Readers, or with `PUT /api/v2/admin/readers/{id}/role`. A row in `admin_account` is the role. There can be several.

- It applies from the person's next request. Taking the role away also ends the administration they have open and forgets the devices they trusted for it. Nobody else's trusted devices change.
- The last admin who can sign in can't be made a reader, step down or delete their own profile: 409 `last_admin`.
- Someone who can't sign in yet can't be made an admin: 409 `role_needs_sign_in`.
- A new admin's phone isn't trusted yet. It asks, and any admin's trusted phone can approve it.
- The code from the server computer always starts over. Entering it removes every admin, and the person who entered it can become the admin. In that session they can also undo the link they just made.

Upgrading keeps the existing admin, their trusted devices and everyone's switches.

Restoring a backup, older ones included, keeps today's admins who are also in the backup. Someone made a reader since the backup stays a reader. If nobody is left, the code from the server computer makes a new admin. While administration was open, versions before roles let a plugin keep an admin's own data under `owner`. The upgrade and a restore copy it to the admin when there is exactly one and the plugin has nothing of theirs yet, and keep the original.

## Telling the person

When someone else changes how a person signs in or what they may do, the server tells that person: a notice in their Inbox, and a notification on every signed-in device that has them on. It says who did it and what changed, and the app shows when. The code is `crates/http/src/api/account_changes.rs`. The notice is saved in the same transaction as the change, so neither exists without the other, and it is only written when something really changed.

| What happened | What the person reads |
| --- | --- |
| An admin made a sign-in code for them | "Alex made a new sign-in code for your account." |
| An admin signed out one of their devices | "Alex signed you out on Sam's iPad." |
| An admin unlinked their other sign-in service | "Alex unlinked your account from the other sign-in service, …" |
| An admin changed their role | "Alex made you an admin." or "Alex changed your role from Admin to Reader." |
| The code from the server computer removed them as an admin | "Someone with the code from the server computer changed your role from Admin to Reader." |

Administration opened with the code from the server computer doesn't prove who is there, so the notice names the code and never a person, even when somebody is signed in on that device. Someone who changes their own role reads "You", and the device they did it on gets no notification.

A sign-in code gives whoever uses it the account, so these notices don't trust the account:

- Nothing in the app or the API removes an Inbox item.
- "Mark as read" counts for one device only. The notice is still new on every other device, and on a device that signs in later, for 30 days. The time is kept as the preference `inbox.seenAt:<device>`.
- They are always among the 60 newest items the Inbox shows, however many others arrive.

Deleting the whole profile still deletes its Inbox. Before confirming, the admin reads that the person will be told.

## A change while a request runs

An admin can save a change while someone's request is running. That request may use the old settings or the new ones, but never a mix that neither allowed. The database makes each statement see one moment, not a whole request, so the code keeps to these rules:

- One statement reads a person's role, switches and libraries together. A save changes them in one write.
- A library opens with one such read. The libraries, downloading and the permission the request asked for are all decided from it, even though the request was already allowed at the door. Suppose one save turns downloads off and adds a library: a download already on its way is refused, and never reaches the new library. Reading apps and AI agents say what they are asking for when they open a library, so the same holds for them. Work that opens a library again, such as a long AI answer, asks again each time.
- `private_to_ai` asks whether someone may use AI and which books are private to AI inside one read transaction (`wordperch_store::at_one_moment`).
- A write that has to depend on the permission asks again inside its transaction, with `Admitted::still`.

The role and open administration are two statements, read in that order. Only an admin can open administration, and once it has ended the same confirmation never becomes valid again. If the second statement finds it open, the person was an admin with administration open at some moment between the two.

## What stays in SQL

Cedar answers one question at a time. Lists filter in SQL with the same facts: `reader_permission.libraries` for libraries, and `principal_id` for everything personal. A test compares the libraries SQL shows a person with the ones the decision allows. Private books stay in SQL as well, because they belong to rows rather than requests.

Rules about state stay in the domain that owns it: the last admin can't be removed, a passkey challenge expires, an approval is used once.

## Remembered answers

The policies compare identities and never look at who someone is. So `crates/permissions` first reduces a question to its situation: role, switches, how they signed in, administration, permission, scope, and whether the thing is theirs or a library they were given. Cedar decides each situation once and the server remembers the answer until it restarts. The facts are never remembered, so a changed role or switch applies to the next request. A policy that names one person or one library wouldn't work, and isn't wanted.

## Adding a permission

1. Add it to `Permission` in `crates/core/src/permission.rs`, with its name.
2. Add an action of the same name to `crates/permissions/policies/wordperch.cedarschema`, and a policy to the file for the people it is for.
3. Add it to the table in `crates/permissions-api/src/contract.rs` and to the one above.
4. Declare it on the operations that need it.
5. Run `tools/dev/cargo nextest run -p wordperch-permissions`. It checks the policies against the schema, strictly and with warnings refused, and every role against every permission.

The server checks its policies when it starts and refuses to start if they don't fit the schema.

## What Cedar costs

Measured on December 23, 2026 with `cedar-policy` 4.16.0, without its default features, on a 32-core Linux builder.

| | |
| --- | --- |
| Loading and checking the policies at startup | 3 to 5 ms |
| Cedar deciding a new situation | about 30 µs, 65 µs with 50 libraries before questions were reduced to situations |
| A remembered answer | 0.06 µs |
| Server binary, stripped `gate` profile | 89.8 MB, 4.4 MB more than without Cedar |
| Added packages | 43, all under licences `deny.toml` already allowed |

The whole branch, with its one check on every request, runs 0.47% more instructions per request than the version before it: 1,734,384 against 1,726,310. These are the medians of 16 runs of each, taken in turn on one machine with `tests/integration/conformance.py --replay 40`. Runs of the same version differ by up to 1.6%, so compare medians and never single runs.

Three things keep it there. The permission an address needs is found in one walk of the address, not by comparing it with every operation. One statement finds a reader's session and library. One read answers everything about a library when it opens.
