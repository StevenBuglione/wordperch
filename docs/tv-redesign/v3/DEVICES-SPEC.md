# WordPerch across devices (v4)

The TV is the reference. Web, tablet and phone keep its look: graphite canvas, cover-tinted light, Newsreader for books, Inter for controls, a white pill for the one primary action, gold only for your place in a book. Each device then gains what its input and screen make possible.

## Frames

| Device | Frame | Safe margins | Input |
|---|---|---|---|
| TV | 1920 × 1080 | 90 / 60 | D-pad, voice |
| Web | 1440 × 900 | 64 / 40 | Mouse, keyboard, voice |
| Tablet | 1194 × 834 landscape, 834 × 1194 portrait | 40 / 24 below the status bar | Touch, Pencil, keyboard |
| Phone | 402 × 874 | 20 / 59 top, 34 bottom | Touch, voice |

## Type

| Role | TV | Web | Tablet | Phone |
|---|---|---|---|---|
| Book title (Newsreader 500) | 104 | 64 | 56 | 40 |
| Answer and sentence headline (Newsreader 500) | 56 | 36 | 34 | 28 |
| Question echo (Newsreader, grey) | 36 | 22 | 22 | 19 |
| Reading text (Newsreader) | n/a | 21 / 1.6 | 22 / 1.6 | 19 / 1.55 |
| Body (Inter) | 26 | 15 | 16 | 16 |
| Label (Inter 500–600) | 24 | 14 | 15 | 15 |
| Smallest | 24 | 13 | 13 | 13 |

## What stays the same everywhere

- Navigation: Home, Series, Authors, Library, plus Search and one mic for Ask. TV, web and tablet put them in a floating pill at the top. Phone uses a floating pill tab bar at the bottom (Home, Library, Search, Notebook) with the mic as a separate round button beside it, the same shape as the TV's mic at the end of the pill.
- One primary white action per view. Selected tabs and filters use the grey pill (#FFFFFF2E).
- Gold (#F4C26B) marks reading position only: progress bars, the current chapter, the focus letter, your place in the scrubber.
- The orb is tinted by the cover and appears only while Ask is listening, thinking or speaking.
- Sample data agrees: Dune, Chapter 7, 38% read, 38 notes, 3 in Chapter 7, about 8 h 40 m left.
- No tracked caps, no dot-separated metadata, no copy that narrates the product.

## What each device adds

**Web**
- Hover previews and right-click menus on covers; keyboard shortcuts (/ search, A ask, R read).
- Native reader with a two-column spread, side panels for X-Ray and notes, and selection actions (Highlight, Note, Ask, Define).
- Ask workspace: type or talk, answers build into a canvas you can rearrange, pin, export as Markdown, and refine by typing into any part.
- Server admin for whoever runs the WordPerch server: overview, libraries, readers and devices, AI and X-Ray jobs, settings, activity.

**Tablet**
- Reader with Pencil: write in the margin, circle a passage to Ask about it, highlight by drawing.
- Split view: book on the left, notebook or Ask on the right, both live.
- Portrait reading as a single tall page; landscape as a spread.

**Phone**
- Native reader with a thumb-reach toolbar and swipe between Read, Focus (one word at a time) and Listen.
- Quick capture: hold the mic to save a thought to the current chapter.
- Remote for the TV: see what's on the TV, pause, ask, capture, all from the phone.
- Read along as audio with a mini player that follows you through the app.

## Ask on bigger screens

The TV keeps answers glanceable. With a pointer, keyboard and touch, answers can be richer:
- Every part is live: tabs, sliders, forms, sortable tables, expandable timelines.
- Type to refine a single part ("only Book One").
- Sources open beside the answer, not over it.
- Answers can be pinned to the notebook as live views or saved as they are.
- Writes (tagging notes, building a plan) are always a visible button, never automatic.

## Screens compared across devices

Home, Library, Series, Authors, Search, Book, Reader, Focus reading, X-Ray, Notebook, Ask, Ask answer, Profile and settings, Sign in. Each has a board per device, and the comparison page lines them up side by side with the TV.

## Where the boards are

The device boards are on the **WordPerch Devices** page of `pen/Wordperch-TV-v2.pen`, one row per device:
- **Web (1440×900), 58 boards, plus one narrow window (760×900):** Home, Library (with the right-click menu), Series, Authors, Search, Book, Reader (two columns, a highlight, a selection menu), Reader contents, Reader display settings, Focus, X-Ray, Notebook, Write a note, Ask answer, Ask workspace (chat docked right), Ask workspace with the chat minimized, Settings (links to Server admin), Sign in, Sign in with a wrong password, a first-day Home, the Reader sending your place to another device, Listen, Notebook organize and export, collections and reading lists, a new edition, Home in the Paper theme, Search with no results, keyboard shortcuts, Your reading stats, Define a word in the Reader, Home in a narrow window, adding books, checking an upload's details, Edit details, a new cover, Home with a new plugin, Book with its audiobook, voices for characters, an audiobook whose chapters differ, the PDF reader, a chapter opener with notes and a map, Before you begin, Reading Dune together, Hardcover sync, Import from Goodreads, Goodreads books to match, Home with the inbox open, and Book with its audiobook in Paper. Round 17 adds the boards listed in its section below.
- **Server admin (web), 19 boards:** Overview, Libraries, Readers and devices (with a device waiting for approval), AI and X-Ray, Settings, Activity, first-run setup (connect Kavita, and ready), Invite a reader, Change model, Update and restore, Requests, Uploads, Plugins, the Audiobooks plugin, Audiobooks, the Hardcover plugin, installing a plugin, and a kids profile.
- **Tablet (1194×834), 41 boards:** the shared screens, an empty Notebook with X-Ray and Ask still loading, Book details, Book in the Paper theme, the Reader with Pencil, Reader search, Reader display settings, X-Ray, Write a note with Pencil, an Ask workspace with the chat docked left, a split view of reading next to Ask, Uploads with the details check beside the list, the comic reader as a spread, read along with the narrator, and Book finished.
- **Tablet portrait (834×1194), 3 boards:** Home, a single-column Reader and Book.
- **Phone (402×874), 75 boards, plus one landscape (874×402):** the shared screens with a floating tab bar and a separate mic, Series list and detail, the Reader with its tap-for-controls overlay, display and contents sheets, an X-Ray sheet, Write a note, the Ask workspace minimized and open, choosing a server, signing in, approving a TV sign-in, the TV remote, quick capture, the read-along mini player, Home while offline, Downloads, a server that can't be reached, a sheet for when another device is further ahead, Who's reading, signing out with notes that haven't synced, Listen, lock screen notifications, a chapter debrief, Up next and lists, Home at the largest text size, Accessibility, the Book menu, Search with recent searches, sharing a quote, home screen widgets, the Reader in landscape, adding books, Uploads, checking details, suggesting a cover, Home with a new plugin, listening with the narrator, Voice, manga panel by panel, Book finished, Kids Home, Welcome, the lock screen with Live Activities, the Dynamic Island, Play on another device, Servers, what your server's AI read, Connected accounts (and with an expired key), Connect Hardcover, Book finished with Hardcover, Inbox, Sleep timer, Reading goals, Customize Home, Siri and Shortcuts, a recording the words can't follow, Listen in Paper, and Your year in reading.
- **Android (412×915), Android Auto (800×480), Wear OS (384×384):** notifications and media, home screen widgets, Now playing in the car and on the watch.
- **CarPlay (800×480), Watch (205×251), Glasses (640×200):** Now playing in the car and on the watch; Focus reading and an Ask answer on the glasses.
- **System (1920×1080), 4 boards:** the app icon and launch, motion, haptics and sound, the Apple TV Top Shelf, and the TV when idle. These sit on the Devices page at y 5600.

All boards use real Kavita covers and the same reading state as the TV: Dune, Chapter 7, 38%, about 8 h 40 m left.

## Reviewing them

Serve `pen/local-library` (for example `python3 -m http.server 8247` from that folder) and open `http://127.0.0.1:8247/prototype/devices.html`.
- **Side by side** (default tab): 38 screens in rows, with TV, Web, Tablet and Phone in columns. Arrow keys move, Enter opens the board live. A screen that doesn't exist on a device shows an empty "Not on Tablet" cell, and the live views skip it.
- **Live board:** the board is the real HTML export. Arrow keys move focus between its controls. At the left or right edge, the same screen opens on the next device. `[` and `]` change the screen. `S` shows all four devices live at once, and Tab moves between them. Esc goes back.
- **Web, Server admin, Tablet, Phone, Android, Car, watch, glasses and System** tabs: every board for that device in order, each one openable live.

On the TV the focused control turns white, as it does on the remote. On the other devices focus is a white ring, the way keyboard focus and touch highlight look there.

The PNGs are the source of truth for layout. In the live HTML, text can wrap a little differently, so the Pencil marks and selection highlights on the readers may sit one line off.

## Round 8 additions

- **Series:** a searchable list next to the selected series. The detail shows every book in the series, with the ones not on the server as dashed slots and a way to ask the admin for them, where you are, and what you've built up so far (people, notes, open questions, time read). On the phone the list opens a detail page.
- **Search in Series and Authors:** a search field at the top of both, on every device, with `/` to focus on web.
- **X-Ray:** a scope switch (this page, this chapter, the book so far), everyone and everything on the page, and a detail with a role, a short description, mentions so far by chapter (the strip stops at your chapter and hides the rest), connections, and moments. Actions: Ask about them, all mentions, save to notebook. Web uses a wide side pane with a list, tablet a pane with chips, phone a sheet.
- **Writing notes:** every note is tied to a place in the book and can quote the passage. Type `@` for a person from X-Ray (only people you've met), `#` for a tag. Web has a formatting bar; tablet switches between Type, Pencil and Voice with the Pencil tool palette; the phone composes full screen with people suggested above the keyboard. The phone notebook has a new-note button.
- **Ask workspace:** parts are live OpenUI components: a family tree, a chapter slider, a sortable table, a chart, a map, a glossary with tabs, a quiz, a plan form with a date, stepper and switch, and notes from the notebook. The selected part shows Refine, Pin, Duplicate and Remove, and the composer refines just that part. The chat docks left or right, floats, or minimizes (⌘ . on web) to a bar at the bottom. On the phone the chat is a bar that opens as a sheet.
- **Standalone sign-in on the phone:** choose a server found on your Wi-Fi, type an address, or scan a code from WordPerch on the web. Then sign in with your Kavita account, or approve the phone from a TV or computer that is already signed in.
- **E-reader controls:** themes (Night, Graphite, Sepia, Paper), text size, brightness on touch devices, font (Newsreader, Literata, Atkinson Hyperlegible, Inter), line spacing, margins, page or scroll, two columns on web, justify, and lock to portrait on the phone. Contents with your position and bookmarks, search in the book that only shows results up to where you are, bookmarks, and a page scrubber with chapter ticks, time left, and "Back to page 128" after a jump. The phone shows all of this when you tap the middle of the page.

## Round 9 additions

These cover the six gaps marked "design before build".

- **First-run setup (admin):** four steps: Claim, Kavita, Access, First scan.
  - Connect Kavita tests the address and key and lists the libraries to include.
  - The last step shows the scan running, says reading can start now, and takes the TV's code.
- **Downloads and offline (phone):**
  - Settings has a Downloads page. It shows storage, a series auto-download switch, and a row for each book: downloaded, in progress (cancel) and stopped (retry). It also lists notes waiting to sync.
  - Offline, Home shows a quiet pill above the tab bar. Books not downloaded dim.
- **Empty, error and loading:**
  - Web Home on a reader's first day: "Pick a first book" with Recently added and Short reads.
  - Tablet Notebook with no notes yet, next to X-Ray preparing and an Ask answer loading.
  - Phone "Can't reach Home Library" with Try again and the downloaded books.
  - Web sign-in after the session expired, with a wrong password.
- **Handoff:**
  - When another device is further ahead, a phone sheet offers to go to its page or stay on yours.
  - The web reader has a Read on menu: this browser, the TVs, the phone, and one in use by another reader.
- **Account (phone):**
  - Who's reading switches profiles; the Kids profile shows its limits.
  - Signing out with unsynced notes offers Export first, or delete, or Cancel.
- **Admin actions:**
  - Invite a reader: Kavita account, libraries, age rating, Ask and downloads.
  - Approve or deny a device in the Readers table.
  - Change model: provider, address, models with sizes, and one that won't fit.
  - Update with live steps, plus roll back and restore a backup.

## Round 10 additions

These cover the "should design" gaps, 7 to 15.

- **Listen:**
  - Phone: full-screen read-along. Previous and next lines are dim and the current line is large. Chapter scrubber (gold), skip back 15 s and forward 30 s, chapter skip, speed, sleep timer, voice, text and output.
  - Web: Listen mode keeps the page with the current paragraph lit, and adds a player bar.
  - Lock screen: playback controls.
- **Notebook:**
  - Organize lists suggested changes, each with Accept or Skip, and Accept all. Merges show before and after.
  - Export: format, folder and what to include. Files changed outside WordPerch get Keep theirs, Use mine or Keep both.
  - Phone chapter debrief is a stack of moment cards with Save and Ask, then Quiz me or Keep reading.
- **Up next and collections:**
  - Web Library gains Up next and Collections chips. Collections shows Kavita collections and your reading lists as cover stacks.
  - Phone has a reorderable Up next with reading lists and collections.
- **Edition changed:** when Kavita replaces a book file, the notes that lost their place are listed. Old and new passages sit side by side, with Use this spot, Pick another spot or Leave it unplaced.
- **Notifications:**
  - Lock screen: TV sign-in approval with Allow and Don't allow, X-Ray ready, and a reading-plan reminder.
  - Admin Requests: book and permission requests from readers, with Mark as added, Allow, Decline and Not now.
- **Accessibility:**
  - Phone Home at the largest text size: stacked buttons, and a tab bar of icons only.
  - Accessibility settings: text size, bold, increase contrast, reduce motion, Focus words at a time, and VoiceOver reading Focus by sentence.
- **Paper theme outside the reader:** web Home and tablet Book on paper. Gold darkens to #A86F12 for contrast.
- **Book menu and details:**
  - The phone "…" menu: Download, Up next, reading list, Details, Mark as finished, Hide from Home, Start over.
  - The tablet Details tab.
- **Search:**
  - Phone search focused, with recent searches, scopes and the keyboard.
  - Web search with no results offers Ask, or a near spelling.

## Round 11 additions

### Your own server

WordPerch is self-hosted, the way Nextcloud is. Each household runs its own WordPerch server next to its Kavita. The TV, web, tablet and phone apps connect to that server by its address, or to one someone shares with them. No board names a particular person's machine.
- **Copy:**
  - Reader-facing copy says "your server".
  - Where one has to be shown, the example is a server named **Home Library** at **books.example.com**, with Kavita at `http://kavita:5000` and Ollama at `http://ollama:11434`.
  - The admin names the server during first-run setup.
- **Connecting:**
  - Phone "Connect to your server" leads with a Server address field.
  - Servers found on this network come next, then a scan code from WordPerch on the web.
  - There is a "No server yet? See how to run one." link.
- **TV:**
  - "Connect to your server" lists the server it found, by name and address.
  - Pairing points to the server's own `/pair` address.

### Nice-to-have gaps, 16 to 20

- **Keyboard shortcuts (web):** `?` opens an overlay over the Reader with three groups: Reading, Panels and Anywhere. Two-step shortcuts read "G then H".
- **Your reading (web):**
  - Books finished, hours, longest streak, and notes and highlights.
  - Hours by month (the current month is dimmed while in progress).
  - Finished by genre, and where you read: TV, phone, web and tablet, plus the usual time of day.
  - The covers finished this year.
  - There is a This year / All time switch.
- **Share a quote (phone):**
  - A card with a blurred cover background, Newsreader quote, title, author and a small WordPerch mark.
  - Styles: Cover, Night and Paper.
  - Share as Image or Text.
  - Only highlights the reader has reached can be shared.
- **Define (web Reader):** selecting "crawler" opens a popover with Define, Translate and In Dune. "In Dune so far" only uses chapters already read. Actions are Save word and Ask.
- **More sizes:**
  - Tablet portrait Book: the cover sits beside the title, and the chapter list runs full width.
  - Phone Reader in landscape: a single centered column with chrome hidden.
  - Phone home screen widgets: Continue reading (large), Today against the reading plan, and Up next.
  - Web Home in a narrow window (760 wide): the hero sits beside a smaller cover, and the since-you-last-read cards go two by two.

## Round 12 additions: adding books and fixing their details

Readers add books and documents from the web, a tablet or a phone. The TV can't add books, but it shows each upload's progress and hands the review to your phone. Every file is checked on your own server before Kavita lists it.

### Adding books

- **Where:**
  - Web: Library has a quiet "Add books" button. It opens a drawer with a drop zone, the target library, and this session's uploads.
  - Phone: "Add books" from Library, or share a file to WordPerch from any app.
  - Tablet: Uploads, with the list on the left and the details check on the right.
- **Formats:**
  - EPUB and PDF go into Kavita as they are.
  - Word (DOCX), Markdown and plain text are turned into EPUB on upload.
  - The size limit is 500 MB, set by the admin.
- **Statuses:** Uploading, Reading the pages, Turning into EPUB, Ready to check, Already in your library (Compare), and Added.
- **Library:** the uploader picks one. The default is Uploads. The admin chooses which libraries take uploads.

### Checking details

- **How it works:** the server reads what the file says about itself, then reads the opening pages: title page, copyright page, contents and first chapters. It suggests a value for each field.
- **What the review shows:**
  - Each row has the field, what the file says, the suggestion, and a reason with how sure it is ("Sure. From the title page", or "Likely. 2023 is when the file was made").
  - Rows with a change are tinted and ticked. You can untick any row.
  - The description is written from the opening chapters only, so it stays spoiler-safe.
- **Actions:** "Add with 5 changes" (primary) or "Keep the file's details".
- **Duplicates:** an upload of a book you already have shows "Already in your library", with Compare. From there it can replace that edition (see the new-edition board) or be added as well.
- **Where changes go:** into the book file itself, so Kavita and every app see them. The original file is always kept.
- **Automatic fixes:** when the server is sure, it fills in details without asking, and the admin can undo them. Anything unsure waits for review.

### Edit details and new covers

- **Edit details** sits on every book: title, author, published, series, language, genres and description. It has a "Check details against the book again" link and a "Change cover" menu.
- **Change cover** offers Upload an image, Use a page from the book, and Design a new cover. Design is the last option, with no AI label and no badge.
- **New cover:**
  - It shows the current cover next to three options, with the selected one ringed.
  - A Direction field ("Night blue and brass, no faces") goes with Try again and More like the selected.
  - Covers are made on your server from the title, author and opening chapters.
  - The current cover is kept, so you can switch back.
  - Actions: Keep current, or Use this cover.
- **Readers who aren't the admin** get "Suggest this cover". The suggestion waits in Admin, Uploads.
- **Stand-ins:** the proposed covers on these boards are typographic placeholders drawn in Pencil, not generated images.

### Admin, Uploads

- **Tabs:** Waiting for you, In progress, Added and Books to check.
  - The queue shows who sent each file, where it goes, its status and one action.
  - Cover suggestions from readers appear in the same queue.
- **Books to check** comes from a weekly look at the existing library: author written last name first, a missing series, a cover only 240 pixels wide. Each has Review.
- **How uploads work:**
  - Fill in details when sure (on).
  - Readers can upload, and which readers.
  - Readers can suggest covers (on).
  - Look up ISBNs online with Open Library (off, because it sends the title and ISBN off the server).
  - The cover model: an image model on the server, for example FLUX.1 schnell on ComfyUI.
  - Which libraries uploads go to.

### TV

- Settings, Library and server, Uploads lists each upload with its status and progress.
- On the upload that's waiting for review, the action is "Send to my phone".
- A QR code opens Add books on your phone (`books.example.com/add`).

## Round 13 additions: plugins, audiobooks and the premium layer

### Plugins

Plugins install on the server. The apps draw what a plugin adds from parts they already have, so new features reach every reader without an app update.
- **Admin, Plugins:**
  - Tabs: Installed, Available and Updates.
  - Installed: Audiobooks 1.2, Voices 2.0, Comics and manga 1.0, Obsidian vault 0.9.
  - Available: Translation, Book club, Goodreads import, Kobo sync.
  - Each plugin says who made it and what it can use.
- **Admin, Plugin page (Audiobooks):**
  - Sections: what it adds, what's new in 1.3, and its settings (the audiobook folder, a Whisper model for matching, auto-sync).
  - Also what it can use, who can use it, its health, and Update or Turn off.
- **New on your server:**
  - Web and phone Home show one quiet card the first time a plugin adds something.
  - A phone app too old for a plugin says "Needs WordPerch 2.1" with Update, and the rest keeps working.

### Audiobooks and voices

- **Admin, Audiobooks:** each book is matched to its audiobook, with a status: Synced, Matching, Chapters differ, or No audiobook.
- **Read along:**
  - The narrator and the text stay on the same word on TV, web, phone, CarPlay and the watch.
  - The word being read gets a gold underline. It is the only gold on the page, as with Focus.
- **Narrator or Voice:**
  - With an audiobook, you choose between the narrator and a server voice.
  - Without one, a server voice reads.
- **Voice:**
  - Settings are voice, pace and warmth.
  - Voices per character is optional. On web, each X-Ray person can get their own voice.
- **Chapters differ:**
  - When the audiobook's chapters don't line up with the book's, the server shows where they split and suggests a match to approve.
  - Nothing changes until someone approves it.

### Formats

- **PDF:**
  - Keeps the page's layout, with fit to width and the page thumbnails beside it.
  - Highlights and notes work as in books.
- **Comics:** a two-page spread on tablet, with the page strip below.
- **Manga:**
  - Panel by panel on the phone, right to left.
  - The page map outlines the current panel in gold.
- **Rich typography:**
  - Chapter openers with an epigraph and a drop cap.
  - Footnotes open in a small popover in place.
  - Figures and maps sit in the text.
- **Stand-ins:** the comic pages and the PDF are drawn in Pencil, not taken from real comics or generated.

### Feel

- **App icon:**
  - An open book on near-black, with a gold dot for your place.
  - It comes in Dark, Light (for Paper), Tinted and Android adaptive versions, plus a layered TV icon whose dot lifts with focus.
- **Launch:**
  - The mark alone on black.
  - The dot then travels to your book's place on Home in 600 ms.
- **Motion:**
  - Cover to book is a 420 ms spring.
  - Page turns: phone slide 260 ms, tablet curl that follows your finger, TV crossfade 180 ms.
  - Focus starts over 600 ms.
  - Sheets use a 350 ms spring.
  - The Ask orb breathes.
  - Loading placeholders hold the exact layout.
  - Reduce Motion replaces every move with a 150 ms fade.
- **Haptics:** a light tick at a chapter end, a soft tap when a highlight is saved, and a success tap once when a book is finished.
- **TV sounds:** quiet, and they can be turned off.

### Moments

- **Book finished:**
  - Phone and TV show the time spent and days.
  - The note you came back to most.
  - A rating only you see (Loved it, Liked it, Not for me).
  - The next book by the same author that's already in your library.
- **Before you begin:**
  - Hyperion, spoiler-free: how the book is built, its length at your pace, and its parts.
  - Choose X-Ray, a reading plan, and whether to start by reading or listening.
- **Reading together:**
  - A household thread for Dune, showing each reader's chapter.
  - Replies and highlights past your chapter stay closed until you get there.
- **Kids:**
  - A simpler Home with a daily reading goal, Keep reading and Read to me.
  - Only books a grown-up added.
- **Welcome:** choose Night or Paper, the text size, and how you like to read (Read, Listen, Focus).

### Places

- **CarPlay:**
  - Uses the audio template: cover, chapter, scrubber, skip and speed.
  - Words are not shown while driving.
- **Watch:** Now playing with a gold progress ring, skip, speed and chapters.
- **Glasses:**
  - Green monochrome at 640×200, for the Even and Mentra adapters in the 2.0 plan.
  - Focus reading shows one word with its gold letter rendered as the brightest green.
  - Ask shows a short answer with "Tap to save to your notebook".
- **Lock screen:** Live Activities for listening and for uploads.
- **Dynamic Island:**
  - Expanded, it has the cover, chapter, progress and controls.
  - Compact, it shows the cover and a gold waveform.
- **Play on:**
  - AirPlay or Chromecast to the Living room TV, picking up at the same word.
  - Speakers play audio only.
- **Servers:**
  - Home Library and a friend's server.
  - Each server keeps its own library, notes and places.
  - Add a server.
- **What your server's AI read:**
  - A dated log of what X-Ray, Ask, Covers and the details check read, and why.
  - The summary says nothing left the server, and outside lookups are off.
  - Clear Ask history, or Download the log.


### Cohesion pass

An audit of all 221 boards checked fonts, gold use, primary buttons and old server names.
- **Admin sidebars:** every admin page now has the same navigation: Overview, Libraries, Uploads, Readers and devices, AI and X-Ray, Plugins, Settings, Activity.
- **Phone settings pages:** Servers, What the AI read and Voice now use the same back link and large title as Accessibility and Downloads.
  - Rule: pages pushed from Settings use a large title.
  - Flows that you finish or cancel (Check details, New cover) use a small centered title.
- **Gold:** the Dynamic Island waveform is now white, and the PDF highlight uses the reader's highlight color.
  - Gold stays on reading position only: progress, the current word or panel, and the Focus letter.
  - The app icon's dot is the one mark-level exception.
- **CarPlay:** the links are white instead of system blue.
- **Settings:** Privacy, which opens What the AI read, now appears on phone, web and tablet.
- **Checked and unchanged:**
  - Only Inter and Newsreader are used, plus the reader font choices (Literata, Atkinson Hyperlegible) and Caveat for Pencil handwriting.
  - No board names a particular server.
  - Glasses stay green because of the hardware display.

## Round 14 additions: Hardcover, Goodreads and the rest of the gaps

### Hardcover

Hardcover has a public GraphQL API, and each reader uses their own API key, so the sync works both ways.
- **What it covers:**
  - Status: Want to read, Reading, Read, Paused, Did not finish.
  - Progress as a percent and a page.
  - Start and finish dates.
  - Ratings.
  - Optionally, lists, which become reading lists.
- **Admin, Hardcover plugin:**
  - Readers connect their own accounts, and the admin never sees a key.
  - Editions are matched by ISBN first.
  - Progress is sent every 15 minutes through a queue (Hardcover allows about 60 requests a minute).
  - Kids profiles can't connect.
  - The page shows who is connected, what the plugin can use, and its health.
- **Phone, Connected accounts:** Hardcover, Goodreads and StoryGraph, plus switches for what Hardcover keeps in step.
- **Connect Hardcover:**
  - Copy the key from your Hardcover account settings and paste it.
  - WordPerch confirms the profile it found.
  - The first sync compares both sides and asks before changing anything.
- **Web, Hardcover:** Needs a look, In step, Not matched and Kept private.
  - When WordPerch and Hardcover disagree, both sides show side by side ("Chapter 7, 38%" and "Page 214, 31%"). You choose one.
  - **Your words as stars:** Loved it is 5, Liked it is 4, Not for me is 2, and you can change these. The words themselves stay private.
  - **Never sent to Hardcover:** uploaded documents, books marked private, and notes, highlights and Ask.
- **Book finished:** phone and tablet show the Hardcover line, "Read, Dec 8", with stars. Stars are white, because gold is only for reading position.

### Goodreads and StoryGraph

Goodreads stopped giving out API keys in 2020, so there is no live sync. WordPerch imports Goodreads' library export file and can make a file to upload back to Goodreads.
- **Import:** a summary first: read and on your server, read but not here, want to read and on your server, want to read but not here.
  - Stars become your words.
  - Review text becomes a private note.
  - Shelves become reading lists.
  - Asking the admin for missing books is off by default.
- **Books to match:** close matches wait for you, with the likely edition selected. Books not on your server stay in Your reading as history.
- **Built in:** Goodreads and StoryGraph imports are part of the app, not plugins.

### Quality of life

- **Inbox (phone, and web from Home):**
  - Replies, finished uploads, cover decisions, Hardcover problems and plugin news.
  - Replies past your chapter show only as "2 replies wait for Chapter 8".
- **Sleep timer:** Off, End of chapter, 15, 30 or 60 minutes. It also offers a fade-out, shake to add 10 minutes, and a Bedtime look that dims and warms the page.
- **Reading goals:**
  - A yearly book goal, a daily minutes goal, and a week of dots.
  - Listening counts, and it can use your Hardcover goal.
  - Missing a day never resets the year.
- **Customize Home:**
  - Reorder or hide rows and pin a collection.
  - Continue reading always stays first.
  - Each device keeps its own order.
- **Siri and Shortcuts:**
  - Phrases: "Continue Dune", "Read to me", "What happened in the last chapter?", "Add a note to Dune", and a sleep timer.
  - Shortcuts actions, including logging a finished book to Hardcover.
- **Your year in reading:** shows only finished books, so it can't spoil anything.
- **Settings:** now lists Privacy and Connected accounts on phone, web and tablet.

### Server admin

- **Install a plugin:**
  - What it can use.
  - The one place it talks to, with everything else blocked.
  - What it can't do.
  - Who can use it.
- **Plugins page:**
  - Now lists Hardcover and Book club as installed, because Reading together uses Book club.
  - Calibre library and Readwise export replace them under Available.
- **Kids profile:**
  - Which collections the child sees, and features such as Read to me and simple Ask (no uploads, no connected accounts).
  - A daily goal, a limit and a bedtime.
  - Their requests.

### When something goes wrong

- **Hardcover key expired:** a plain card explains that your reading is safe, with Reconnect. The account row says "Key expired Dec 7. Nothing sent since."
- **Words can't follow the narrator:** a quiet notice above the player says the words will pause in Chapter 9 because the recording adds a scene. The audio keeps going, and you can tell the admin.
- **Goodreads rows that need you:** the Books to match page.
- Errors use one small red dot. The text stays grey, with no red paragraphs.

### Android

- **Notifications:** Android draws the media card. WordPerch sets the cover, the chapter and the gold progress. Reply works from the notification.
- **Home screen widgets:** Continue (Read, plus Listen), the yearly goal, and a highlight.
- **Android Auto:** the media template with Now playing, Up next and Chapters. No words are shown while driving.
- **Wear OS:** a round Now playing screen with the gold ring at the edge.
- **Font:** the system draws its own chrome. WordPerch's own text stays in Inter.

### Coverage

- **TV:**
  - Choose a voice.
  - Before you begin.
  - Reading together, which you can read on the TV and reply to from your phone.
  - A kids Home.
  - The "new on your server" card over Home.
- **Tablet:** read along with the narrator, with the player as a floating bar under two columns, and Book finished.
- **Paper:** Listen with the narrator, and Book with its audiobook.
  - Paper colors: cream #F4F1EA, ink #1D1B18, grey #6B655C.
  - Reading position turns #A86F12, so it holds on cream.

## Round 15: every row on every device

Side by side now has no empty cells. Each of its 30 rows has a TV, web, tablet and phone screen.
- **TV:**
  - Comics as a spread, with Page, Panel and Spread modes. Left and right turn the page, and Select steps to the next panel.
  - Settings, Connected accounts: you can see Hardcover, Goodreads and StoryGraph and what Hardcover keeps in step. Connecting happens on your phone, so the TV never sees a key.
  - An inbox panel over Home: replies are read on the TV and answered from your phone.
  - Read along in Paper.
- **Web:** Book finished (the tablet layout at desktop size), and a kids Home with the kids tab bar at the top.
- **Tablet:**
  - Home with the "new on your server" card.
  - Home with the inbox open.
  - Voices for characters.
  - Before you begin.
  - Reading Dune together, with the thread and the shared highlights side by side.
  - Settings, Connected accounts.
  - A kids Home.
  - The Paper cell uses the existing Tablet · Book, Paper theme.
- **Phone:** Before you begin (the cover beside the title, then setup and Begin), and Reading together (members stacked, thread, composer).

## Round 16: TV Series, Authors and Inbox follow web and tablet

The TV now uses the same structure as web and tablet for these three screens. It keeps TV sizes: 22 to 24 pt for rows, 64 pt titles and 64 pt buttons, with one white focused control.
- **Series:**
  - A left column with a search field ("Search 412 series") that has a mic for voice search.
  - Filters: All, Reading, Not started and Finished.
  - A list grouped into Reading and Not started.
  - The detail on the right shows:
    - The title, author and progress.
    - Continue and Ask about the series.
    - Publication or Chronological order.
    - The whole series, with books not on your server as outlined slots.
    - A line offering to ask the admin to add the missing books.
    - Where you are, with Recap and Who's who.
    - In this series so far.
  - The poster grid is kept on the canvas as "Superseded · TV · Series (poster grid)".
- **Authors:**
  - Search with voice, filters (All, Reading, Finished), an A to Z list and an index rail.
  - The detail shows:
    - Start and Ask buttons.
    - Your books with their state.
    - Books not on your server.
    - Ask about his books.
    - Your reading.
  - The old version is kept as "Superseded · TV · Authors (v3)".
- **Inbox:**
  - An inbox button with a white unread dot sits beside the avatar. It opens the same popover as web and tablet, with the same items and the same "Mark all read".
  - On TV the reply is "Reply by voice". Hardcover review points to your phone.
  - Home's Continue reading button dims while the popover has focus.
- **Search:** the full Search page stays a TV keyboard with voice, because typing with a remote needs it. The Series and Authors lists now also have their own search field.

## Round 17: the premium layer, then the design system

Round 17 closes the gaps from the premium review. The rules are now written down in [DESIGN-SYSTEM.md](DESIGN-SYSTEM.md), which includes a screen inventory of all 38 rows. Side by side has 38 rows with no empty cells. Totals:

| Group | Boards |
|---|---|
| Web | 58, plus 1 narrow window |
| Server admin | 19 |
| Tablet | 41, plus 3 portrait |
| Phone | 75, plus 1 landscape |
| System | 4 |

- **Small fixes:**
  - Screens that had two white buttons now have one. The rest dim while a card or popover is open: Invite a reader, Book with a new edition, Home with something new on your server.
  - The letters on the TV Authors A to Z rail are 20 pt.
  - The TV nav avatar was a blue gradient in the Top Nav component. It is now graphite #3A3A3C like every other device, and the 15 TV boards that use it were re-exported.
- **Settings:** Settings has the same 12 sections in the same order on every device:
  - Reading
  - Voice and Ask
  - Notes and export
  - X-Ray and spoilers
  - Devices (Companion on TV)
  - Notifications
  - Accessibility
  - Library and server
  - Privacy
  - Connected accounts
  - Account
  - About

  New pages on TV, web, tablet and phone:
  - **Notifications:** what reaches you on each device, quiet hours, nothing during a reading session, and spoiler-safe replies.
  - **Accessibility** (new on TV, web and tablet): text size, bold text, reading font, contrast, reduce motion, words that follow the voice, and screen reader detail. Web keeps a preview.
  - **Your data:** what the server keeps, export everything, Ask history, forget a book, delete my profile.
  - **Help and what's new:** what's new in 2.0, guides, feedback to your server's admin, and the version.

  Phone Settings adds Notifications and Accessibility rows after Devices.
- **Offline:**
  - TV and web show "Can't reach Home Library" with Try again as the one primary. Below it are the books saved on this TV or kept in this browser.
  - Tablet Home works offline: books that aren't downloaded dim, and a banner says that 2 notes will sync later.
  - Tablet also has Downloads on this iPad.
- **Loading:** Home skeletons on all four devices keep the layout and the live navigation, with one shimmer band.
- **Your year in reading** on TV (one story at a time, Send to my phone), web and tablet (stats, finished covers and moments, with Share your year).
- **Sleep timer** on TV, web and tablet: End of chapter by default, fade out over the last minute, and on TV, Put Apple TV to sleep after.
- **System:**
  - **Apple TV Top Shelf:** Continue reading as a wide card with progress, and Up next.
  - **TV idle:** after 5 minutes, one of your highlights over the blurred cover, with the book and a clock.
- **Deviations fixed** after the design system was written:
  - Phone large titles are all 34/700.
  - Three new TV boards replace cells that borrowed other screens:
    - **TV · Reader · Display:** a Display panel over the read-along page, with Text size focused. Theme, font, spacing, margins, lines on screen and word lighting are in the panel, and changes show on the page behind it.
    - **TV · Reader · Controls:** a scrubber across the book with chapter ticks. Gold stops at your place, page 142. The white scrub head at Chapter 9 says it is ahead of you and keeps its text hidden. Below are Back to page 142, Contents, Search this book, Bookmarks and Display.
    - **TV · Reader · Spoken note:** the note you just said, pinned to the passage, with Save note, Say it again and Finish on my phone. Playback pauses while it's open.

