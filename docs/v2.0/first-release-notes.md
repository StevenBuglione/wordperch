# Draft: notes for the first release

**A draft of December 27, 2026. Nothing is published.** The text between the two lines is for people who read. It says only what has been tried, and the [table below](#what-stands-behind-each-sentence) names the proof. How it gets into the release is in [Merge the first release](../contributing/releases.md#merge-the-first-release).

<!-- The notes begin here. -->

WordPerch is a reader for the books you already have. It runs on your own computer, and you read in a browser.

This is the first beta. Keep a copy of your books and of WordPerch's backups somewhere else.

### Read the way that suits the moment

- **Page** is a book page. You choose the letters, the spacing and the colours.
- **Focus** shows one word at a time, at your pace.
- **Listen** reads aloud with your device's voice and marks the words as it goes.

You can switch between them in the middle of a chapter. Nothing starts to play until you say so.

### Your books

- WordPerch reads a folder of books on your computer, or a Kavita library.
- It opens EPUB, KEPUB, FB2, PDF and comics (CBZ, CB7 and CBR), and plays audiobooks.
- It doesn't open copy-protected books or Kindle files. It tells you so when you try.
- Books and PDFs can be up to 32 MB, comics up to 512 MB.
- WordPerch sets the text of a book itself, so a book's own fonts and page design aren't shown.

### Keep what you find

- Highlight a passage, write a note, and go back from the note to its place in the book.
- Turn a passage into a card and look at it again later.
- Everyone in your home has their own account, with their own places and notes.
- Your place is kept on your server, so another browser goes on where you stopped.
- Keep a book in your browser to read it without a connection. Scanned PDFs need the server.

### AI is your choice

You can read, take notes and review your cards without AI. It stays off until the person who runs the server turns it on. AI answers can be wrong.

### What you need

- A Linux computer with an Intel or AMD processor. We tried Debian 12, Ubuntu 24.04 and Fedora 45.
- A recent browser: Chrome or Edge 119, Firefox 120, Safari 18.2, or anything newer.
- For reading away from that computer, a secure address. Setup can make one with a Tailscale account.

One command installs WordPerch and shows a link. The [install guide](https://github.com/StevenBuglione/wordperch/blob/main/deploy/server-manager.md) has every step.

### Updates

WordPerch tries a new version on a copy of your data first. If the new version doesn't start properly, the old one comes back by itself. You can also go back one version. Your notes and places come along. Accounts, libraries and settings return to how they were before the update.

WordPerch has no service of its own that your server reports to. A server installed from a release asks GitHub for new versions, and you can turn that off. Anything you connect, such as Tailscale or an AI account, talks to the company behind it.

### What we don't know yet

- **There is no app to download.** The apps for iPhone, Android and Android TV exist, but you would have to build them yourself.
- **Real phones and tablets:** we tried the browser version on computers and on simulated phones. Nobody has yet written down how a whole chapter goes on a real one.
- **Screen readers:** nobody has yet used VoiceOver or TalkBack through a whole visit.
- **Raspberry Pi and other ARM computers:** there is a version for them, but nobody has started it.
- **Firefox on Windows, Mac and Android, and Safari on a Mac:** not tried.
- **Ogg audiobooks** don't play on an iPhone or in Safari. WordPerch says so.
- **Spanish** is a draft made by a machine. Languages written from right to left aren't supported.
- **The last page you turned** can be lost if the browser or app is closed within two seconds.

Did something go wrong? [Tell us](https://github.com/StevenBuglione/wordperch/issues/new/choose), and leave out the titles of private books and the address of your server.

<!-- The notes end here. -->

## What stands behind each sentence

| What the notes say | Proof | Before it is published |
| --- | --- | --- |
| Page, Focus and Listen in a browser | [Client checks](../contributing/flutter-client.md#verify-locally) | – |
| File types, sizes and what is refused | [Formats](platform/ebook-formats.md), [PDF](platform/pdf-reading.md), [comics](platform/comic-reading.md), [audiobooks](platform/audiobooks.md#which-files) | WAV wasn't tried in a player |
| A folder or Kavita | [Folder library](platform/folder-library.md), [Kavita 0.9.1.4](platform/kavita-component.md) | Name the Kavita version if someone asks. No other was tried |
| Places on another browser, reading without a connection | [Interrupted edits](../contributing/flutter-client.md#interrupted-edits-and-study-reviews), [offline](platform/offline.md#limits) | – |
| AI stays off until it is turned on | [Support by device](intelligence/support.md#what-each-account-can-do) | The owner's two answers about plans ([#69](https://github.com/StevenBuglione/wordperch/issues/69), [#170](https://github.com/StevenBuglione/wordperch/issues/170)) may add a sentence |
| Debian 12, Ubuntu 24.04 and Fedora 45 | [Server manager](platform/server-manager.md#where-the-code-is), in virtual machines | – |
| One command installs it | Tried with a stand-in release page, last on Ubuntu 24.04 ([#344](https://github.com/StevenBuglione/wordperch/issues/344#issuecomment-8119624654)) | **Not true until the release is signed and uploaded.** Then try it once from GitHub |
| A secure address with Tailscale | [One real account](platform/server-address.md#checking-and-updating-it), with a browser. No phone | – |
| Updating and going back | [Rehearsals](WP-10-OPERATIONS.md#rehearsal-with-two-versions), and from the app on an emulator ([#346](https://github.com/StevenBuglione/wordperch/issues/346#issuecomment-8119625301)) | – |
| Whom the server contacts | [Recorded in a virtual machine](platform/server-manager.md#what-a-server-contacts-by-itself) | The record is in round 291, not on `main` yet |
| What we don't know yet | [Release readiness](release-readiness.md) | Take a line out when the owner's sitting has shown it |

`deploy/whats-new/0.1.0.txt` is what the app shows under "What's new". Today it holds four lines about the icon on an iPhone's Home Screen, written for the server that already runs. Someone who installs WordPerch for the first time has no older icon, so it needs new lines before the bundles are built.
