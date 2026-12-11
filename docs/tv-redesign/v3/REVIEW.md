# WordPerch TV v3.2 review

An independent design critique of all 35 boards (2026-12-08), plus my own pass. It explains why the boards still read as AI-made and lists the fixes applied in v3.3.

## Why it reads as machine-made

1. **Labels above everything.** Tracked capitals such as "CONTINUE READING", "YOUR NOTE · CHAPTER 2", "WORDPERCH ASKS" and "MADE WITH" sit over almost every block. Hierarchy should come from size and position.
2. **Dots between every fact.** Lines like "48 chapters · 612 pages · About 14 h · 12 notes" are strung together instead of written as a sentence or a column.
3. **Cards inside cards.** Notebook, Notes, Organize, X-Ray and Composed view nest bordered boxes. The component kit is the stock icon-tile feature grid.
4. **Gold means everything.** It covers progress, mics, labels, rules, dots, chips, the orb and an avatar, and the same warm vignette is on most screens.
5. **Letter avatars.** Characters and authors are coloured initials. The two profiles are both "SB".
6. **The product narrates itself.** Permanent hint lines, "Nothing leaves your server", "kept tidy by WordPerch", and the generator's component names shown to the user.
7. **Numbers disagree.** Notes are 12, 38 or 2 depending on the screen, "3 notes" shows two, speed is 340 or 350, and a placeholder cover and a fake QR code are visible.
8. **Every screen ends the same way.** A white pill, grey pills and a gold mic. Four chip styles and five focus styles.

## Rules for v3.3

- **Type.** Newsreader for book content only (titles, passages, quotes, answers). Inter for controls. No tracked capitals. Sizes are 96, 64, 40, 32, 28 and 24, with nothing under 24 on a TV screen.
- **Colour.** Graphite UI. Each screen's colour comes from the book's cover. Gold marks only the reading position: the focus letter, progress and the chapter you're in. Notes are shown by structure (a rule in the margin), not colour.
- **Focus.** A text control turns white. A cover scales to 1.06 with a soft shadow. Nothing else moves, so no label drops and no neighbour is pushed.
- **One mic.** Ask lives at the end of the tab bar. In the reader, Ask is one of the pause actions. The remote's mic key is a shortcut only if the TV passes it through, which needs checking on the BRAVIA.
- **Back only goes back.** It closes the current layer and never moves forward. Destructive dialogs open with focus on the safe choice.
- **Rows, not card grids,** for anything that's a list.
- **No self-description.** Hints appear once, the first time, then go away.

## Fix list (ranked)

1. Remove tracked capital labels and rewrite dot strings as plain phrases.
2. One focus treatment everywhere.
3. Limit gold to the reading position. The voice orb takes the current book's colours.
4. Replace character and author initials with names in type.
5. Remove card-in-card nesting: Notebook, Notes, Organize and Composed view become rows.
6. Keep every board inside the 90/60 safe area.
7. Make the numbers agree: Dune has 38 notes, 3 of them in Chapter 7, read at 350 words a minute.
8. Minimum 24 px text and stronger greys.
9. The paused reader keeps Resume plus three actions, with the rest under More, and is titled by chapter.
10. Fix Back copy. The sign-out dialog defaults to Cancel.
11. Remove the extra hero mic buttons.
12. Remove self-narrating copy and the component names shown on generated screens.
13. Keep layout fixed under focus (Series, Authors, Who's reading, Book).
14. Two chip styles only, and no unlabelled icon buttons.
15. Hide the server's network address on pairing.

## Open risk

On many Android TV remotes, including Sony's, the mic key goes straight to Google Assistant. Until hold-to-talk is shown to work on the BRAVIA, the design treats the on-screen mic as the main way in.

## Round 5 (v3.4)

**Ask is now a conversation, not a screen.** The full-screen orb session is gone. Ask listens at the bottom edge (a glow, a small orb, your words live) over whatever you were doing. While it thinks, the screen recedes and the answer's layout appears. As it answers, the voice says two sentences and the parts fill in. When it's done it keeps listening and offers three follow-ups. Earlier turns fold into one chip, and short answers stay in a lower third over the book. Six new boards, plus a flow board for the states and remote mapping. The old Listening and Answer boards are kept in the file, renamed "Superseded".

**New screens:**
- First launch (find your library)
- Read along
- Errors and empty states
- Notebook Themes, Quotes, People and Words

**Fixes from the critique pass:**
- **One focus per screen.** A selected tab or filter is now a grey pill, never the white focus style. This fixes Home (recap card), Book Notes, Notebook and its four tabs, Authors and Reading plan.
- **One mic.** Six "Ask …" buttons used the mic icon. They now use a speech bubble; the mic stays in the nav and in the reader's pause actions.
- **X-Ray word:** the icon-only focused button now reads "Back to reading".
- **Composed view:** uses the answer frame (question at top, full width). The mic "Follow up" button is gone and the timeline is stretched across the screen.
- **Notebook themes:** dot separators replaced with quoted note titles.
- **Captured:** "Hold the mic" changed to "Press the mic" (hold-to-talk is unverified on the Sony remote).
- **Component masters:** caption text raised from 22 to 24 px.

**Skills used:** impeccable (critique and anti-slop rules), interface-design, frontend-design, apple-hig, tvos-design-guidelines and leanback-to-compose-tv-migration are installed in `~/.claude/skills`. Rejected after review: ui-ux-pro-max (web catalogue, script-driven), taste-skill (installs a Stop hook), ui-craft (phone-only, scripts), Vercel's skills (web code review, remote instructions).

**Still open:**
- Reading insights uses a row of big numbers, which the skills flag as a template tell.
- The logo choice.
- Testing the conversation on the Sony with a real remote.

## Round 6 (v3.6)

**OpenUI review.** I checked OpenUI 1.0–1.3 against WordPerch and added eight boards: spoiler horizon slider, tabs, a generated form, refine in place, sources, a live answer, a fallback for a part that fails, and pinned views. Details are in UX-SPEC "More of what OpenUI can do".

**Independent critique, fixes applied:**
- **One focus per screen:** the Library and Series filters are now grey. X-Ray's "You are here" bar is now gold, and so is the paused scrubber.
- **Mock-up notes removed:** "Sample text for the mock-up", "Paraphrased…", "Press Down…", "Select a person…", "Sundays in white", and the self-describing hints.
- **Sample data agrees:**
  - About 8 h 40 m left on Home matches the reading plan (5 evenings at about 1 h 45).
  - Read along totals 26 minutes for Chapter 7.
  - Organize says "8 notes".
  - Pinned views shows 4 everywhere.
- **One question style:** every echo of what you asked is Newsreader 36 in grey, with no quotes.
- **Title scale:** name titles 88, sentence titles 56. Utility titles are Inter Semibold 56, down from Bold 64–88.
- **Chapter row:** read chapters are quiet. The current chapter is lighter with the gold bar, and unread chapters are dimmest. The copper gradient is gone.
- **Smaller fixes:**
  - The X-Ray card opens above its chip.
  - "Add reader" sits on the same line as the other readers.
  - Quote tiles size to their content.
  - "Imperium." has no stray space.
  - The headline widow and the subtitle wrap are fixed.
  - The Read along and Mute chips now line up with the right margin.

**Still open from the critique:**
- One shared book hero between Home and Detail.
- Two pill heights everywhere (64 and 48).
- Fixed orb geometry on Debrief and Quick answer.
- Fewer card containers on the X-Ray card, Organize and the Reading plan.
- The row of big numbers on Insights.

## Round 7: web, tablet and phone (v4)

**New:** 52 device boards on the WordPerch Devices page: 15 web, 6 server admin, 15 tablet, 2 tablet portrait and 17 phone. They are reviewed at `prototype/devices.html` (see DEVICES-SPEC.md, "Reviewing them").

**Fixed from the independent critique:**
- **Phone tab bar:** now the spec's Home, Library, Search and Notebook with 13px labels. It sits above scrolling content with a fade behind it. Series and Authors open from Library chips and have a back link.
- **Stray layers removed:**
  - A duplicate ambient fade dimmed tablet Home.
  - A fade covered the split view's reader footer.
- **One mic per view:** the phone search field no longer has its own mic.
- **One data story:**
  - You read on the phone yesterday and are on the TV now.
  - Six books are in progress.
  - Series "In progress" shows exactly the four series being read.
- **Utility titles:** admin titles, figures and model names use Inter, as on the TV. Settings titles do too.
- **Admin warnings:** shown in orange, not reading gold. Routine activity rows no longer have dots, and the "Problems" count matches the rows.
- **Ask workspace:** the selected part and the Paul node use the grey selected state. The part toolbar is docked in the card header.
- **Readers:** selection is warm grey instead of navy. The Pencil loop hugs its line. Reader tools are 44pt on tablet.
- **Focus reading:** has a back control on every device.
- **Copy and spacing:**
  - "Sign in to the living room TV?"
  - Touch wording on tablet Ask.
  - "Spoken while reading" replaces "Spoken on G2".
  - Tighter Book, Authors, X-Ray and Ask answer layouts.

**Still open:**
- In the live HTML, the reader selection and Pencil marks can sit one line off, because the browser wraps text a little differently from Pencil.
- Phone filter chips are 34px tall. Their hit areas need padding to reach 44pt in the build.
- The selection menu sits over the line above the selection, as iOS does. Flip it below when there is no room.

## Round 8: pushing the devices further

**Asked for:**
- Search in Series and Authors.
- A Series that uses the bigger screens.
- A better X-Ray.
- Writing notes directly.
- Richer OpenUI built views with a chat that docks left or right and minimizes.
- Standalone phone sign-in.
- Standard e-reader controls.

**New and rebuilt boards (17 rows on the review page now):**
- **Series and Authors:**
  - Series is a searchable list beside a full-series detail, plus a phone detail page.
  - Authors has search on every device.
- **X-Ray:** rebuilt on web, tablet and phone.
  - Scope switch, name search, and the people and places on the page.
  - Mentions by chapter that stop at your chapter, connections, and moments.
- **Write a note:** web (formatting, @people, #tags), tablet (Type, Pencil or Voice, with the Pencil palette), phone (compose with people suggested above the keyboard).
- **Ask workspace:**
  - Web, chat docked right with the position menu open.
  - Web with the chat minimized to a bar.
  - Tablet, chat docked left.
  - Phone, chat as a bar and as an open sheet.
  - Parts include a family tree, chapter slider, sortable table, chart, map, glossary tabs, quiz, plan form, and live notes.
- **Phone sign-in:** choose a server, then sign in or approve from another device.
- **Reader controls:**
  - Contents and display settings on web.
  - Search and display settings on tablet.
  - Tap-for-controls, display and contents sheets on the phone.
  - The controls include themes, size, brightness, font, spacing, margins, page or scroll, columns, justify, a portrait lock, spoiler-safe search, bookmarks, and a page scrubber with "Back to page 128".

**Fixed from the independent critique:**
- **Spoilers:**
  - A notebook question no longer says it is answered later in the book.
  - Book search no longer counts the hidden later results.
- **Sheets and popovers:** opaque, so no text shows through.
- **Copy:**
  - Removed product-narrating copy from the parts and the note editor.
  - The mentions header now reads "18 in 5 of 7 chapters".
  - The Chapter 7 row says "You're here" instead of the book percentage.
- **Chat position:** a single button opens the menu; there is no second set of icons.
- **Fewer controls:** the note editor has one voice input.
- **Layout:**
  - The @-menu sits below the line being typed.
  - The map labels Arrakis, and table cells no longer collide.
- **Navigation:**
  - The phone note returns to the Notebook and has tags.
  - The reader bars on web and tablet gain Contents and Bookmark buttons.
- **Touch targets:** display settings rows are 44pt or more.
- **X-Ray:** tablet gets name search; phone X-Ray gets moments.

All three items left open here were fixed in round 9.

## Round 9: final polish

Three reviewers checked every web, admin, tablet and phone board, and a fourth looked for missing flows.

**Round 8 open items, fixed:**
- **Authors:** search and filters, an A–Z rail, and a full detail with owned and missing books, ask chips and reading stats, on all three devices.
- **X-Ray chips:** grouped into People and Places and terms on tablet, and People and Also here on phone.
- **Series:** Finished filter on all three.

**Data that disagreed, now consistent:**
- Dune has 374 pages, so page 142 is 38%.
- The notebook has 5 questions, and open questions say "Open" with no lock.
- Duncan returned in Chapter 6.
- The X-Ray strip ends at Chapter 7 with a gold bar, and the workspace chart uses the same mentions.
- The reading plan says 15 minutes a day finishes by 13 January.
- Other readers on the admin board have their own progress.
- The admin Overview lists the stopped Piranesi X-Ray, so 4 things.
- Admin clocks agree.
- The Readers table includes this browser.

**Consistency:**
- One reader bar on web and tablet: sidebar, title, mode switch, T, X-Ray, Notes, Bookmark, mic. Web readers use the page scrubber.
- One reading type per device: web 21/1.62, tablet 22/1.6, phone 19/1.62.
- The tablet display popover keeps the spread under it.
- One suggestion chip style, a grey Inter pill, replaces the italic outlined chips.
- No letter avatars in X-Ray or the @ menu, and avatars are graphite.
- Utility titles on sign-in, server and approve screens use Inter.

**Layout:**
- Edges snap to 64 on web, 40 on tablet and 20 on phone.
- The tablet nav pill sits 24 below the status bar.
- Phone top controls start at the safe area.
- The quick capture mic stays in the bar.
- "Back to page 142" sits above the scrubber.
- Phone Settings has a way back.

**Copy:**
- Removed: "Nothing leaves this server", page-describing admin subtitles, "Tap a column to sort it", the permanent swipe hint, the drag hint and "I won't look ahead".
- Sign-in offers "approve from a device that's signed in".
- "Don't allow", "350 words a minute", "Night", "2 am", "Update model".
- Icon-only buttons gained labels: Catch up, Ask, Save, Export.

**Still open (small):**
- Phone library titles can wrap to several lines; the build should clamp them to one.
- Touch targets under 44 on chips keep their look and need padded hit areas in the build.
- Phone answers still mix Inter bullets with Newsreader.

**Design gaps found.** All 20 gaps are now drawn (see DEVICES-SPEC, rounds 9 to 11). Round 11 also makes every board server-agnostic: readers connect to their own WordPerch server, and no board names a particular machine. Round 12 adds uploads, a details check before books reach Kavita, Edit details with quiet cover proposals, an admin Uploads page, and TV upload status (see DEVICES-SPEC). Round 13 adds server plugins that reach the apps without an app update, audiobooks synced word by word with voices, PDF, comics and manga, rich typography, the app icon, motion and sound, Book finished, Before you begin, reading together, kids, welcome, CarPlay, watch, glasses, Live Activities, Play on, multiple servers, and a log of what the server's AI read. Round 14 adds a two-way Hardcover sync, a Goodreads import and export file (Goodreads has no API), an inbox, a sleep timer, reading goals, Customize Home, Siri and Shortcuts, a plugin permission sheet, admin controls for kids, error states, Android (notifications, widgets, Auto, Wear OS), Paper versions, tablet and TV coverage, and Year in review. Round 15 fills every remaining side-by-side cell, so each of the 30 rows has TV, web, tablet and phone. Round 16 rebuilds TV Series, Authors and Inbox on the web and tablet structure, with search and voice search in the lists. Round 17 adds notifications, accessibility, your data, help, offline, loading, year in review and sleep timer screens on every device, the Apple TV Top Shelf and idle state, and one settings order everywhere. The rules are now in DESIGN-SYSTEM.md.
- **Design before build:**
  1. Server first-run setup.
  2. Downloads and offline.
  3. Empty, error and loading states on web, tablet and phone.
  4. Position conflict and handoff between devices.
  5. Account: switch reader and sign out.
  6. Admin action flows: invite, approve, add a library, change model, update, restore.
- **Should design:**
  7. Full-screen Listen.
  8. Notebook organize and export.
  9. Up next and collections.
  10. Edition changed.
  11. Notifications and the admin request inbox.
  12. Accessibility at large text, reduce motion and high contrast.
  13. Light theme outside the reader.
  14. The book "…" menu and Details.
  15. Search edge cases.
- **Nice to have:**
  16. Web shortcut overlay.
  17. Reading stats.
  18. Quote cards.
  19. Define popover.
  20. Wider device coverage.
