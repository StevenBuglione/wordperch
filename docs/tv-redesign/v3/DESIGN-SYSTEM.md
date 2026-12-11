# WordPerch 2.0 design system

December 9, 2026. This document records the design as drawn after Round 17. It is the reference for building the TV, web, tablet and phone clients.

The boards are the source of truth for layout. This document is the source of truth for rules. When the two disagree, fix the board or change the rule here. Don't leave them apart.

- **Design file:** `docs/tv-redesign/pen/Wordperch-TV-v2.pen`.
  - TV boards are on the **Wordperch TV 3.0** page.
  - Every other device is on the **WordPerch Devices** page.
- **Review page:** serve `pen/local-library` and open `http://127.0.0.1:8247/prototype/devices.html`. Side by side shows 38 screens across TV, web, tablet and phone (see [Screen inventory](#screen-inventory)).
- **Related docs:**
  - [UX-SPEC.md](UX-SPEC.md) covers the TV's modes and decisions.
  - [DEVICES-SPEC.md](DEVICES-SPEC.md) explains each round's boards.
  - [REVIEW.md](REVIEW.md) is the critique history.

## Principles

1. **The book is the brand.** The canvas is graphite and the light comes from the cover. Book text is set in a serif. Nothing decorative competes with the cover or the page.
2. **One primary per view.** There is exactly one white control. Everything else is glass or text.
3. **Gold means "where you are".** Use gold only for reading position.
4. **Never spoil.** Every fact, reply, recap and search result stops at the reader's place. Where something is hidden, say so: "2 replies wait for Chapter 8".
5. **Your server, your data.** WordPerch talks to the reader's own server, called Home Library in sample copy. No board names a machine or a cloud. Data stays on the server unless the reader exports it.
6. **Same screen, native hands.** Every screen keeps one structure on every device. Each device then adds what its input allows: the remote and voice on TV, a pointer and keyboard on web, Pencil on tablet, the thumb on phone.

## Tokens

### Color

| Token | Value | Use |
|---|---|---|
| canvas | `#0A0A0B` devices, `#0B0B0C` TV (`$v3-canvas`) | Page background, under the cover ambient. |
| raised | `#1C1C1E` (`$v3-raised`) | Solid panels and sidebars. |
| high | `#2C2C2E` (`$v3-high`) | Banners and raised controls on raised panels. |
| glass nav | `#1C1C1EB3` (web, tablet), `#1C1C1EBF` (phone) with background blur | The floating nav pill, the phone tab bar and the mic. |
| popover | `#1C1C1EF7`, stroke `#FFFFFF1A` 1 px | Popovers, sheets and menus. |
| fill 1 | `#FFFFFF0A` | Quiet tiles, such as saved books when offline. |
| fill 2 | `#FFFFFF0F` | Cards, such as Since you last read and Moments. |
| hairline | `#FFFFFF14` (`$v3-hairline`) | Dividers, row strokes, icon wells and skeleton bars. |
| control | `#FFFFFF1F` | Secondary buttons, idle switches, and controls dimmed under a scrim or popover. |
| glass control (TV) | `#FFFFFF24` (`$v3-glass`) | Idle TV buttons over art. |
| selected | `#FFFFFF2E` | The current tab, filter or sidebar item. Selected is not the same as focused. |
| text 1 | `#F5F5F7` (`$v3-text`) | Titles and body. This is also the white of the primary button and of TV focus. |
| text on white | `#0A0A0B` | Labels on the primary button and on focused TV controls. |
| text 2 | `#D1D1D6` / `#C7C7CC` | Secondary labels and settings values on devices. |
| text 3 | `#A1A1A6` (`$v3-text-2`) | Metadata and captions. |
| text 4 | `#8E8E93` / `#6E6E73` (`$v3-text-3`) | Footnotes, timestamps and group headers. |
| avatar | `#3A3A3C` | Avatars are graphite with initials, never colored. |
| gold | `#F4C26B` (`$v3-accent`) | Reading position only. |
| error | `#FF453A` | A small dot beside a problem. Never a whole red surface. |
| scrim | `#00000080` | Behind TV sheets and popovers. |

Gold appears only in these places:
- Progress bars and the progress line in heroes.
- The current chapter.
- The focus letter in Focus reading.
- The current word in read-along.
- Your place in a scrubber.

It is never used for focus, unread, new, links, buttons or charts.

**Paper theme.** Paper is a full theme, not just a reader background.

| Role | Value |
|---|---|
| Paper | `#F4F1EA` |
| Ink | `#1D1B18` |
| Grey | `#6B655C` |
| Gold | `#A86F12` (reading position, darkened so it holds on cream) |

Primary buttons invert to ink with paper text.

**Cover ambient.** Each hero and book screen places a blurred crop of the cover behind the content ("Ambient"), then fades it to the canvas ("Ambient Fade").
- Year in review uses a warm gradient instead: `#2A2219` to canvas.
- The ambient goes away while loading and when no cover exists.

### Type

Use two faces and nothing else:
- **Newsreader** for book titles, passages, quotes, answers and notes.
- **Inter** for every control and label.

There are three exceptions, all intentional:
- Caveat for Pencil handwriting on tablet.
- Literata as a reader font choice.
- Atkinson Hyperlegible as the accessibility reading font.

| Role | TV | Web | Tablet | Phone |
|---|---|---|---|---|
| Book title (Newsreader 500) | 104 to 132 | 64 to 84 | 56 to 68 | 40 to 44 |
| Answer, sentence headline (Newsreader 500) | 56 | 36 | 34 | 28 |
| Page title (Inter 600 to 700) | 56 / 700 | 30 / 600 | 30 / 600 | 34 / 700 large title |
| Question echo (Newsreader, grey) | 36 | 22 | 22 | 19 |
| Reading text (Newsreader) | 34 to 52 read-along | 21 / 1.6 | 22 / 1.6 | 19 / 1.55 |
| Body (Inter) | 26 | 15 | 16 | 16 |
| Label (Inter 500 to 600) | 24 | 14 to 15 | 15 to 16 | 15 to 16 |
| Smallest | 19 for footnotes, 22 otherwise | 12 to 13 | 13 | 13 |

Type rules:
- On TV, nothing interactive is smaller than 22 pt. Footnotes and sync times may use 19 pt.
- Use sentence case everywhere. No tracked caps, no all-caps labels, no dot-separated metadata ("Chapter 7 · 38%" becomes "Chapter 7, 38% read").
- Use real typographic quotes and apostrophes: “ ” ’.
- Numbers in progress, times and stats use Inter. Never use Newsreader for a number inside a control.

### Shape

Pills are always fully round: radius = height ÷ 2.

| Part | TV | Web | Tablet | Phone |
|---|---|---|---|---|
| Button (pill) | 64 | 44, compact 40 | 46 | 50 |
| Nav pill | 64 | 52, radius 26 | 54, radius 27 | Tab bar 62 high, radius 31, with a 62 round mic |
| Small cover | radius 10 | 6 | 6 | 6 |
| Hero cover | radius 10 | 14 | 11 | 8 |
| Card | 22 | 12 to 14 | 14 | 14 |
| Settings row or group | 18 | 10 | 10 | 8 |
| Popover or sheet | 24 to 38 | 22 to 24 | 24 | 26 top corners |
| Icon well (empty and error states) | 96, radius 28 | 64, radius 18 | 64, radius 18 | 64, radius 18 |

### Space

| Device | Frame | Safe margins | Grid gap |
|---|---|---|---|
| TV | 1920 × 1080 | 90 / 60, content often starts at 160 | 20 to 30 |
| Web | 1440 × 900 | 64 / 40 | 14 to 24 |
| Tablet | 1194 × 834, portrait 834 × 1194 | 40 / 24 below the status bar | 14 to 20 |
| Phone | 402 × 874 | 20 / 59 top, 34 bottom | 10 to 14 |

Spacing comes from a 2-point scale. The common steps are 4, 6, 8, 10, 12, 14, 16, 18, 20, 24, 30 and 44. Don't use odd values outside the ones the layout grid needs.

### Elevation and glass

- **Glass** is only for controls over content: the nav, the tab bar, the mic, reader controls, toasts, banners and popovers.
- **Shadows:**
  - Covers and popovers cast one soft shadow: 0 24 60 `#000000B0`, scaled by device.
  - Focused TV tiles lift with a larger shadow.
  - Cards don't cast shadows.
- **Scrim:**
  - A modal on TV puts `#00000080` over the page.
  - Every control under the scrim dims to `#FFFFFF1F`, so the only white control is the one inside the modal.

### Motion

| Motion | Duration and easing |
|---|---|
| Focus and press | 200 to 300 ms, ease-out. TV tiles scale 1.06 to 1.08. |
| Backdrop crossfade | 400 ms. |
| Sheets and popovers | Rise and fade, 300 ms. They close faster than they open. |
| Ask parts streaming in | Fade and rise, one part at a time. |
| Skeleton shimmer | One slow band, 1.6 s a pass. |
| Idle highlight on TV | Changes every 30 s with a slow drift. |

With **Reduce motion** on:
- Fades replace slides and scaling.
- The ambient stops drifting.
- The shimmer stops.
- The idle highlight changes without moving.

## Components

The Pencil file's **WordPerch Kit** page holds these parts as reusable components, each with a `device` variant axis and the code contract in its metadata. The contract is exported to `design/kit/components.json`, with a golden image per variant. Most existing boards were drawn before the kit, so they aren't linked instances yet. Phase K3 rebuilds them from the kit. In code, build each part once, with the same name and props as its kit component. See [the design kit chapter](../../v2.0/09-design-kit.md).

| Component | Anatomy and rules |
|---|---|
| **Nav pill** | Search icon, Home, Series, Authors, Library, mic. The current tab uses the selected fill. TV, web and tablet center it at the top. The avatar sits top right, and on TV the inbox button with its unread dot sits beside it. |
| **Tab bar (phone)** | Home, Library, Search, Notebook in a floating pill, with a separate round mic to its right. Series and Authors are reached from Library. |
| **Button** | An icon (optional) and a label. Variants: **primary** (white, text on white), **secondary** (control fill), **dimmed** (control fill at rest under a scrim or popover), and **focused** (TV only: white, scaled). Labels are verbs, such as "Try again" and "Continue reading". |
| **Chip / filter** | A pill with a label and an optional count. One is selected at a time and uses the selected fill. |
| **Cover** | A real cover image at 2:3, with a hairline edge on dark covers. Placeholder covers are blocks drawn in Pencil, never generated art. |
| **Progress** | A 3 to 5 pt track at `#FFFFFF33` with a gold fill, plus text such as "Chapter 7, about 8 h 40 m left". |
| **Card** | A fill 2 card with a small Inter label above a Newsreader line. Used for Since you last read, Moments and Up next. |
| **List row** | Cover or icon, title, metadata, and an optional trailing value, chevron or action. The selected row in a master–detail list uses the selected fill. |
| **Settings row** | A label, an optional description line, and one trailing control: a value, a chevron, a switch or a button. Group headers are small grey Inter text. |
| **Switch** | 44 × 26 on devices: on is white with a dark knob, off is the control fill. TV shows "On" or "Off" as a value instead. |
| **Segmented control** | Two to four options in one pill, such as Narrator / Voice or Publication / Chronological. |
| **Search field** | A pill with a search icon, placeholder text naming the count ("Search 412 series") and a mic. On TV it opens the letter grid. |
| **Popover** | Anchored to the control that opened it. It has a header, items and one action. Used for the inbox, the sleep timer and the Book menu. |
| **Sheet** | Phone and tablet: rises from the bottom with a grabber. TV: a right-hand panel over a scrim. |
| **Banner / toast** | A high pill with an icon and one sentence ("Offline. 2 notes will sync later."). It sits above the tab bar or the home indicator and never covers the primary button. |
| **Large title** | Phone pushed pages and top-level tabs use a 34/700 title under a back chevron. |
| **Sidebar (settings)** | A profile header, then the 12 sections listed below with an icon each. One item is selected. |
| **State block** | An icon well, a title, one or two sentences, actions (one primary), and an optional "last synced" line. Used for empty states and errors. |
| **Skeleton** | See Loading below. |
| **Avatar** | A graphite circle with initials. Kids profiles use the same shape. |
| **Orb** | Tinted by the cover. Shown only while Ask is listening, thinking or speaking. |

## Devices

### TV (tvOS and Android TV)

- **Focus:**
  - Exactly one focused element at a time. It is solid white with dark text.
  - Tiles scale up and show their title.
  - Every screen opens with focus on the primary action. Focus is never invisible and never gold.
- **Moving around:**
  - Up, down, left and right move between controls in reading order.
  - Back always goes one level up.
  - Play/Pause plays and pauses audio anywhere.
  - The remote's mic button opens Ask.
- **Sizes:**
  - Controls are 64 high.
  - Rows are 22 to 26 pt.
  - Content stays inside the 90 / 60 safe area.
  - Keep large type at 10 feet. Don't shrink type to fit more rows.
- **Text entry:** the TV never asks for a key or password. Sign in shows a code, connecting accounts and replying go to the phone, and search uses the letter grid or voice.
- **Settings:** a left column of categories 62 high, and the selected category's rows on the right. The first row is focused. Companion replaces Devices.
- **System surfaces:**
  - **Top Shelf** shows Continue reading as a wide card with progress, and Up next as covers. Select opens the book at your place.
  - **When idle**, after 5 minutes still, the TV fades to one of your highlights, with the book and a clock at the bottom.

### Web

- **Pointer:** covers show a hover preview, and right-click opens the Book menu.
- **Keyboard shortcuts:** `⌘K` searches everything, hold `A` to ask, `G` then `H` goes Home, and `?` opens the shortcut sheet. In the reader: arrows or Space turn the page, `/` searches the book, and `B`, `T`, `F`, `L`, `X`, `N` and `C` open bookmark, display, Focus, Listen, X-Ray, Notebook and Contents. Keyboard focus is a white ring.
- **Layout:**
  - Content screens use the floating nav at the top.
  - Settings use a sidebar beside a content column.
  - Ask docks its chat on the right.
- **Narrow windows** (the 760-wide board) stack the hero and keep the nav pill.
- **Server admin** is web only. For an admin, the Settings sidebar has a Server admin link below About.

### Tablet

- **Same structure as web,** with touch sizes and the status bar respected.
- **Pencil:** write in the margin, circle a passage to Ask, highlight by drawing.
- **Split view:** the book on the left and the notebook or Ask on the right, both live. Ask docks on the left on tablet.
- **Orientation:** portrait is a single tall page, landscape is a spread. Comics use spreads in landscape.

### Phone

- **Navigation:**
  - The floating tab bar and mic are at the bottom.
  - Pushed pages have a back chevron and a large title.
- **Actions** are within thumb reach. Sheets are preferred over full pages for quick choices.
- **Reader:** tap for controls, and swipe between Read, Focus and Listen.
- **Quick capture:** hold the mic to save a thought to the current chapter.
- **The phone is the TV's keyboard:**
  - It approves TV sign-ins.
  - It replies to threads.
  - It connects accounts.
  - It acts as a remote.

### Beyond the four

- **CarPlay and Android Auto:** Now playing only.
- **Watch and Wear OS:** Now playing, with the chapter, the time left and the speed.
- **Glasses:** Focus reading and short Ask answers.
- **Android phone:** follows the phone boards with Material system surfaces: notifications, media and widgets.
- **System boards:**
  - The app icon and launch.
  - Motion and sound.
  - Top Shelf.
  - TV idle.

## Patterns

### One primary

Each view has exactly one white control. If a popover, sheet or scrim opens over a view, the page's primary dims to the control fill until it closes. Destructive actions are never the primary. They are secondary buttons with a confirming sheet.

### Settings

Settings has the same 12 sections, in the same order, on every device:

1. Reading
2. Voice and Ask
3. Notes and export
4. X-Ray and spoilers
5. Devices (Companion on TV)
6. Notifications
7. Accessibility
8. Library and server
9. Privacy
10. Connected accounts
11. Account
12. About

Web and tablet use a sidebar. TV uses a category column. Phone uses grouped rows that push to pages with large titles. Help and what's new is the last row of phone Settings. On web and tablet it opens under About.

### Popover, sheet or page

| Use | When |
|---|---|
| **Popover** | A short list tied to one control: the inbox, the sleep timer, the Book menu. |
| **Sheet** | A choice or a short form that returns you to the same place: display settings, contents, X-Ray on phone, a delete confirmation. |
| **Page** | Anything with its own history, or longer than a screen: a settings section, a book, an author. |

### Inbox and notifications

The inbox holds:
- Replies.
- Finished uploads.
- Cover decisions.
- Sync problems.

Unread is a white dot. The app icon never shows a count.

The reader chooses per kind of alert which devices may notify. Quiet hours hold everything in the inbox. Nothing interrupts a reading session; it waits until the reader stops.

### Offline and "can't reach your server"

Show a state block titled "Can't reach Home Library", using the server's own name. Under the title, say what still works.

Actions:
- **Try again** (primary).
- **Read what's saved** (TV only).
- **Change server.**

Below the block, list what is saved on this device. While offline:
- Notes wait to sync, and the banner says how many.
- Books that are not downloaded dim to 30%.
- Downloaded books are marked "Downloaded, with audio".
- Each device names its own storage: "Saved on this TV", "Kept in this browser", "Downloads on this iPad", "On this iPhone".

### Loading

- The skeleton keeps the screen's exact layout:
  - Text becomes a rounded bar at the hairline color, 0.62× the font size high.
  - Covers become blocks at fill 2.
  - Buttons become empty pills.
  - Gold progress fills become control-fill grey.
- The ambient is removed.
- Navigation, the avatar, the status bar and the tab bar stay live, so the reader can leave.
- One shimmer band crosses the screen, and stops with Reduce motion.
- Show the skeleton only after 300 ms, so fast loads never flash.
- Never use a spinner on a whole screen.

### Empty states

Each empty state uses a state block that says what will appear and how to start it, such as "No notes yet. Notes you write while reading collect here, by chapter." Don't add illustrations.

### Errors

- Errors are calm and specific. They say what happened, what still works, and one action.
- A red dot marks the item with the problem. The rest of the screen stays normal.
- Problems with keys or accounts link to Connected accounts. On TV, they say to fix it on your phone.

### Spoilers

- X-Ray, search, Ask, recaps, Who's who, Reading together and Year in review stop at the reader's place.
- Hidden content always says what is waiting: "Hide replies past my chapter", "Only finished books appear".
- Before you begin describes a book's structure without its plot.

### Voice and Ask

- One mic, at the end of the nav or beside the tab bar, or on the remote.
- Ask answers are built from the component set. Every part is live.
- Writes, such as tagging notes or building a plan, are always a visible button, never automatic.

### Sharing and Year in review

Sharing is always optional, and the reader always sees what is shared first. Year in review counts finished books only.

### Kids

A kids profile has:
- A simpler Home with a daily goal ("12 of 20 minutes").
- Keep reading and Read to me.
- Its own tab bar: Home, My books and Listen.
- Only books a grown-up added. The empty state says so: "More books appear here when a grown-up adds them".

## Accessibility

### Text and contrast

- Every screen is designed to hold at the largest text size. The Phone · Home at largest text board is the test.
- At larger sizes, rows stack their trailing value under the label instead of truncating it.
- **Increase contrast:**
  - Text 3 and text 4 become text 2.
  - Glass becomes solid raised.
  - Focus rings get thicker.
- **Bold text** switches Inter to the next weight up, and Newsreader to 600.
- **Reading font:** Atkinson Hyperlegible is offered beside Newsreader and Literata.
- **Contrast:** body text keeps at least 4.5:1 on its background, and large text and controls keep 3:1.
  - Text 4 (`#6E6E73`) is used only at 19 pt and up on TV, and only for non-essential footnotes on devices.
  - Text 4 `#6E6E73` measures 3.9:1 on the canvas, which is why its use is limited. Text 3 `#A1A1A6` measures 7.7:1.
  - On Paper, the grey `#6B655C` measures 5.1:1 on cream. Paper gold `#A86F12` measures 3.8:1: enough for bars and markers, so it is never used for text.

### Motion and sound

Reduce motion is described under Motion above. Read-along word highlighting can be turned off under Listening, "Words follow the voice".

### Targets

| Device | Minimum target |
|---|---|
| TV | Controls 64 high. |
| Phone and tablet | 44 × 44 pt minimum. Rows are at least 44 high. |
| Web | 32 px minimum for icon buttons. Labeled buttons are 40 to 44 high. |

### Screen readers and focus order

Every screen has a defined reading order. VoiceOver, TalkBack and the TV focus engine follow the same order:

1. Navigation (the nav pill or the back button) and the page title.
2. The primary content, in visual reading order: hero title, author, progress, then the primary action, then secondary actions.
3. Rows of content, top to bottom. Within a row, read start to end. A row is announced as a group: "Since you last read, 4 items".
4. The tab bar (phone) last.

Labels:
- **Covers** read as the title, author and state: "Dune, Frank Herbert, Chapter 7, 38% read".
- **Progress** reads as words, not "38 percent bar".
- **Icon-only buttons** have a label naming the action: "Ask", "Inbox, 3 unread", "More for Dune".
- **Skeletons** are hidden from screen readers. The screen announces "Loading Home" once, then "Home" when ready.

Moving focus:
- When a popover or sheet opens, focus moves to its first item and stays trapped inside it. Escape or Back closes it and returns focus to the control that opened it.
- On TV, the focus engine never skips the primary action, and never lands on a dimmed control behind a scrim.

## Right-to-left languages

For right-to-left locales (Arabic, Hebrew, Persian, Urdu), the whole layout mirrors:
- The nav order runs right to left. The avatar moves to the left.
- Sidebars and master–detail lists move to the right.
- Back chevrons, "next" chevrons and disclosure arrows point the other way.
- Progress bars, scrubbers and the read-along track fill from right to left.
- Rows put the cover on the right and the trailing value on the left.
- Swipe directions mirror: swiping toward the start of the line goes back.

Some things never mirror:
- Book covers and other images.
- Clocks and timers.
- Media transport icons (play, back 15, forward 30).
- The mic, the search glass and checkmarks.
- Numerals inside a word, such as "Chapter 7".

Two directions are separate:
- **The direction of a book** comes from the book, not from the interface language. An Arabic interface can read an English book left to right, and an English interface reads manga right to left. Page turns, spreads and the reader's progress follow the book's direction.
- **The direction of user text** in notes and Ask is detected per paragraph.

Fonts: Newsreader and Inter don't cover Arabic or Hebrew. Use a matched pair: a book face and a UI face with the same weights, chosen per script. Never substitute a different face per word.

## Translation and long strings

- **Room to grow.** Plan for labels 35% longer than English, and up to 100% for labels under ten characters. Buttons grow wider; they never truncate. If a pill row runs out of room, it wraps to a second line on devices and drops to icon-plus-short-label on TV.
- **Truncation:**
  - Titles take up to two lines, then end in an ellipsis at a word boundary.
  - Book titles and author names are never truncated in the hero. The type size steps down instead, by up to two steps.
  - Metadata may truncate at the end.
- **No assembled sentences.** Write every sentence whole in the string file, with placeholders: "{count} replies wait for Chapter {chapter}". Use the locale's plural rules (one, few, many, other).
- **Formats:** dates, times, durations, numbers and percentages use the locale's formats. "8 h 40 m left" is a formatted duration, not a fixed string. Times follow the device's 12-hour or 24-hour setting.
- **Text in images:** none. Year in review and quote cards render their text live.
- **Pseudo-locale:** every new screen is checked with an expanded pseudo-locale and a right-to-left pseudo-locale before build sign-off.

## Copy

- Speak to the reader as "you". Call the server "your server", or use its name. Don't name a machine, a host or a vendor in sample copy.
- Keep labels short and verbs first: "Try again", "Read what's saved", "Send to my phone".
- Don't narrate the product ("WordPerch uses AI to…"). Say what the reader gets.
- Sample data agrees everywhere:
  - Dune, Chapter 7, 38% read.
  - 38 notes, 3 in Chapter 7.
  - About 8 h 40 m left.
  - Narrated by Scott Brick.
  - Last synced today at 9:12 PM.

## Screen inventory

These are the 38 rows of Side by side. Each ID is the board's node ID in `Wordperch-TV-v2.pen`. TV boards are on the Wordperch TV 3.0 page, and the rest are on the WordPerch Devices page.

| Screen | TV | Web | Tablet | Phone |
|---|---|---|---|---|
| Home | `W0Rane` | `ojQtV` | `wBr5L` | `w7rHm` |
| Library | `R462r` | `lfhSD` | `yx9LA` | `HCOPO` |
| Series | `BY3ih` | `f3IK6M` | `mCtqT` | `gS4NR` |
| Authors | `P3ILcd` | `a9nRk` | `pvmrv` | `oMoyb` |
| Search | `sjOYb` | `xmPO1` | `RDifF` | `KTXNd` |
| Book | `V3cR5` | `xuuRp` | `ORMce` | `vGBcf` |
| Reader | `qAchL` | `qhPTE` | `sAGAf` | `nEA7V` |
| Reader controls | `aK5Yz` | `g4MIa` | `uvlmb` | `v14RM` |
| Display settings | `IFFaN` | `hAUOh` | `lqcTb` | `gt6Qp` |
| Focus reading | `wbiBK` | `WhSgQ` | `OdRhk` | `M33F9` |
| X-Ray | `fDmzd` | `MWpYm` | `yyYLk` | `KgMlW` |
| Notebook | `nncxF` | `f0gPwJ` | `WI5dJ` | `b1UTPy` |
| Write a note | `TUHsR` | `NS3db` | `FQ8Oe` | `FzuCH` |
| Ask answer | `enxDv` | `vNBCs` | `bPaT3` | `o85Tsw` |
| Ask, built views | `IUUpL` | `sOmsr` | `ypzJx` | `z8tetq` |
| Settings | `jPWCF` | `m09HGl` | `c3xAU` | `ZQdSq` |
| Sign in | `nqoLy` | `cJVvl` | `Go5MA` | `y4yYSC` |
| Empty, offline and errors | `d418Y` | `idFaH` | `Gapzs` | `g1swTP` |
| Uploads | `zZqIf` | `sTHPm` | `c8SPE` | `jWWm3` |
| New on your server | `q49dw` | `y7179` | `PM5aZ` | `X3Vay` |
| Audiobooks, read along | `j93rEc` | `M2MJSV` | `sXEZr` | `k61mCd` |
| Voices | `ThjjB` | `HoOqO` | `lA4tb` | `OxcP8` |
| Comics, manga and PDF | `I5uT0g` | `f0tPx` | `aTtG0` | `eo3at` |
| Book finished | `FN861` | `P5Wlae` | `Lm5pz` | `O6wd7` |
| Before you begin | `lSVXq` | `OfElw` | `EFfQS` | `v9b3k` |
| Reading together | `q966C0` | `bC9N0` | `malLg` | `Yjax7` |
| Kids | `jPggm` | `d2bpRX` | `t4wSe` | `N3OQD` |
| Hardcover and Goodreads | `jACz8` | `a2bUOJ` | `w6OT57` | `ge6n6` |
| Notifications | `bYK3U` | `FyfMQ` | `mxQYg` | `nvkTI` |
| Accessibility | `ROu15` | `hXulD` | `Cd58E` | `E4vClU` |
| Your data | `XqYcT` | `fP5Hf` | `XfANA` | `fvheX` |
| Help and what's new | `xcTx6` | `H8LBY` | `aly4j` | `H0Vp1s` |
| Offline | `DcMZM` | `Tvjja` | `qTWDk` | `l2KVI` |
| Loading | `PkWV1` | `hzKUg` | `MFt8m` | `Sc72y` |
| Your year in reading | `eet0s` | `lnvAk` | `TToyy` | `w6INI` |
| Sleep timer | `aWkKw` | `K1e7r` | `wnKeL` | `dSo3q` |
| Inbox | `Fx20W` | `C5vPM` | `xjWWF` | `bPEqk` |
| Paper theme | `r6zq5K` | `jx8FU` | `uATyh` | `Zltuj` |

Some screens exist on only one device. They are in the review page's device tabs:

| Group | Boards |
|---|---|
| Web | 58, plus 1 narrow window |
| Server admin | 19 |
| Tablet | 41, plus 3 portrait |
| Phone | 75, plus 1 landscape |
| Android, Android Auto, Wear OS | 5 |
| CarPlay, Watch, Glasses | 4 |
| System | 4: the app icon and launch, motion and sound, Top Shelf, TV idle |

Superseded TV boards are kept for reference on the Wordperch TV 3.0 page at y 18000. Their names start with "Superseded".

## Known deviations

None. The three deviations found at Round 17 were fixed:
- Nine phone titles that were 32/700 are now 34/700 (Library, Authors, Series, Settings, Who's reading, Sign out, Add books, Uploads, and Library with the read-along player).
- TV Display settings has its own board: a Display panel over the reader, so the change shows on the page behind it.
- TV Reader controls and TV Write a note have their own boards. Before, they borrowed the TV Book and Notebook boards.

Each TV, web, tablet and phone cell in Side by side is now its own board.

## Changing the system

1. Draw the change in Pencil first, on every device it affects. Real covers come from `local-library`. Nothing is AI-generated.
2. Export the PNG and HTML, add the board to the review page, and confirm there are no empty cells and no broken images.
3. Update this document, the round notes in DEVICES-SPEC.md and the summary in REVIEW.md in the same change.
4. Check one primary, gold only for position, the type sizes for the device, and the reading order.
