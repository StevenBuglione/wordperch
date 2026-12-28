# Lending a book to another reader

Decision record for [#100](https://github.com/StevenBuglione/wordperch/issues/100). One reader can lend a book to another reader in the same household for a while, without the owner changing either reader's library access in Kavita.

## Decision

- **What can be lent.** A reader can lend any book they open through their own access to another active reader of the same server. The borrower must be unable to open it themselves (`borrower_has_book`), and it must be within the borrower's own age limit (`loan_age_limit`), judged by [the library's rule and the book's own rating](library-identity.md#age-limits). Books a reader has borrowed can't be lent on.
- **When the age limit says no.** The lender is told at once that the book is past the other reader's age limit, and no loan is made. If the borrower's limit or the book's rating changes later, the book leaves the borrower's Home and can't be opened. The loan itself runs on, so the book returns if the limit allows it again before the due day. The lender isn't told.
- **How long.** A loan lasts **21 days**. The borrower can renew it **once**, for 21 more days from its due date (`loan_renewed` after that). A reader can have at most 20 loans out at once (`loan_limit`), and a book can be lent to a borrower only once at a time (`loan_exists`).
- **How the borrower reads it.** The server opens the book through the **lender's** library account, as it does for the lender. The borrower never holds the lender's key or credentials. The borrower's own account is still checked on every open: a signed-out, deactivated or removed borrower gets nothing, and their own age limit applies.
- **No copies.** A borrowed book can't be downloaded as an original (`download_denied`) or kept on a device, and the server keeps no offline access for it. An ended loan removes the borrower's offline access to the book.
- **What stays the borrower's own.** Their place, notes, highlights, bookmarks and confirmed reading are keyed by their own reader and the work or edition, never by the loan. They stay after the loan ends and are there again if they borrow the book again or get their own access to it.
- **How a loan ends.**

  | Reason | When |
  |---|---|
  | `returned` | The borrower gives it back. |
  | `recalled` | The lender asks for it back. |
  | `expired` | Its due date passes. It is ended the next time either reader's loans, Home or the book are read. |
  | `lender_lost_access` | The lender's own library no longer lets them open the book. |
  | `lending_off` | The owner turns lending off. Every open loan ends. |

- **When a loan only pauses.** If the lender's library no longer accepts the lender's key, the loan stays and the book can't be opened until the lender links the library again (`loan_paused`, 503). The borrower is told that the book isn't available right now, never why. The lender can still ask for the book back meanwhile, and the due date doesn't move. If the lender's link is taken away or their library is turned off, the loan ends at once.
- **Who is told.** Each loan has one line in each reader's Inbox, replaced as it changes: "Alice lent you Mara's Key", "Bob gave back Mara's Key", "Alice asked for Mara's Key back", "Your loan of Mara's Key has ended", "Mara's Key is back". These notes show even when the owner has turned off admin notices.
- **The owner's switch.** Your server → Libraries → **Readers can lend books**, `lending` in `/api/v2/admin/settings`. It's on by default. Turning it off ends every open loan and hides Lend in the book menu; turning it back on starts no old loans again.
- **Several libraries (#186).** `book_loan.book_id` is the work ID (#90), the same ID the reader uses everywhere. A loan opens whichever library's copy the lender opens, so it keeps working when a work has copies in more than one library. The borrower needs no link to that library: Home, notes and the Inbox take the book's title and author from the lender's copy.

## API

| Request | What it does |
|---|---|
| `GET /api/v2/books/{id}/loans` | The reader's loan of the book, or the loans they made of it and whom they could lend it to. |
| `POST /api/v2/books/{id}/loans` `{ "borrower": … }` | Lends the book. |
| `POST /api/v2/loans/{loan}/renew` | Renews the borrower's loan once. |
| `DELETE /api/v2/loans/{loan}` | The borrower gives it back, or the lender recalls it. |

A borrowed book's detail has `loan` (`lender`, `dueAt`, `canRenew`). Home has a **Borrowed** row (`shelves[].id = "borrowed"`) with the reader's borrowed books, soonest due first, and a started borrowed book is also in Continue reading.

## Clients

- **Book menu**, on phones, tablets and the web: "Lend" opens a page listing whom the book is lent to, with "Ask … for it back", and whom it could be lent to. A borrowed book shows "Borrowed from Sam", with Renew and "Give it back to Sam".
- **Book page**, on phones, tablets, the web and TVs: "Borrowed from Sam until Jan 13" under the title. Download and Keep on device are hidden.
- **Home**: the Borrowed row comes before Recently added, since a loan has a due date. It can be moved or hidden like the other rows, and a device with a saved order gets it at the end.
- **TV**: shows borrowed books and the loan line, but doesn't lend, renew or give back.

## Alternatives considered

- **Give the borrower access to the library.** The owner can already do that, and it opens every book in it. Lending is for one book and ends by itself.
- **Send the borrower the file.** It couldn't be taken back, and the lender's library may not allow it.
- **One reader at a time**, as with a paper book. The lender keeps reading while the book is lent: this is one household, and a lock would only get in the way.
- **Terms for each library.** No library plugin says yet whether its books may be lent. The owner's switch is for the whole household, and whoever lends decides for their own library. A library with terms of its own needs a rule here first.
- **Asking for a book in the app.** That would have to show readers what others have, which the lender's library may keep from them. It's later work; until then they ask in person.

## Verification

- `crates/http/src/api/catalog/scheduled/tests/lending.rs` lends across two libraries, with the borrower in only one of them: Home, age limits, copies, the refused file, what the lender sees, and the notes that stay.
- The conformance suite lends with synthetic readers through a stand-in Kavita: "a book is lent, and lending refuses in order" (`crates/conformance/src/suite/books.rs`), renewing once, returning and recalling (`annotations/highlights.rs`), and the lender losing access (`detail.rs`).
- `crates/library/tests/loans.rs` covers renewing once, ending when due, Inbox notes and the owner's switch, against the real schema.
- `crates/store/tests/continuity.rs` checks that loans survive every upgrade.
- `tests/integration/flutter_loans.py` lends, renews, returns and recalls in a real browser, at the sizes of a tablet and a phone. A borrowed book offers no download and can't be kept on the device.
- `apps/flutter/test/wide_book_test.dart` and `book_menu_test.dart` cover the loan line and the menu.
