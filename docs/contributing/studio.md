# WordPerch Studio

[Flutter design and review plan](flutter-design.md) covers shared navigation, materials, the listening journey and the work still awaiting sign-off.

[Objective #282](https://github.com/StevenBuglione/wordperch/issues/282) tracks delivery. The design under review must be the screen a reader receives. Review data is disposable. A screenshot, mock response or TV-sized viewport alone cannot qualify a feature.

[Review mobile Focus](mobile-focus.md) covers RSVP themes, recognition, guide lines, extra dimming and playback on the three phone layouts.

## Delivery record

| Work | Outcome | Evidence required |
| --- | --- | --- |
| [F0–F2](https://github.com/StevenBuglione/wordperch/issues/283) | Inventory, design system, ownership and dependency rules | Strict analyzer, layer checks, connected state and interaction tests |
| [F3–F6](https://github.com/StevenBuglione/wordperch/issues/284) | Live Studio, real reader shell, gallery, comparison, journeys, Home, library and playback | Exercise application navigation and behavior on deterministic books |
| [F7–F9](https://github.com/StevenBuglione/wordperch/issues/285) | Ask, Notebook, study, accounts and administration | Exercise the same controllers and editors, restricted capabilities and return paths |
| [F10–F11](https://github.com/StevenBuglione/wordperch/issues/286) | Retire duplicate screens and qualify design iteration | Twelve layouts, behavior, visual and motion evidence, accessibility and isolated release check |

## Inventory at d8310a226

The [route inventory](../../tests/fixtures/flutter/routes.json) contains 207 review IDs and 21 reader routes. The original web review imported 111 files under features, of which 86 were exclusive to review. Its static dependency graph reached none of the 275 files under reader. Those counts describe imports including conditional alternatives, not runtime bundle contents. Keep the source of each screen explicit.

| Area | Application owner under apps/flutter/lib/reader | State extremes and interactions |
| --- | --- | --- |
| Connect, SignIn, Pair, Setup, FinishOnWeb | application, access_page, setup_page, pair_screen, session_host | Signed out, expired, back, restricted reader and TV handoff |
| Home | workspace, shelves, home_hero | New, resumed, offline, busy, failed, long titles, no art, retry, scroll to top |
| Book, Shelf, Remote | details, book_sections, library_grid, search, collections, search_groups, remote_screen | Chapters, metadata, person, author, series, no results, filters, back, remembered query |
| Reader, Finished | reading_page, reading_session, focus, page_controls, reading_dock, listen_view, printed_reader, finished_book | Page, Focus, Listen, chapter, X-Ray, labels, rate, play, pause, exit, restore, PDF and comic |
| Ask, Chat, Debrief | ask, ask_controller, chat, voice, study, debrief | Empty, passage, context, model, streaming, cancel, unavailable, citation, quiz, recap, drafts |
| Notes tab, journal, page | sample_pages, notes, journal, notePage, notePageLong, notesOlder | Write, move, link, picture words, undo, search, empty, offline, 500 lines |
| PlaceNotes, FinishNote, NoteSuggestions, NoteHistory, NoteProposal, Export | notebook, notes, highlights, annotation_editor, note_history, note_suggestions, export_page | Create from blank, edit, source, undo, linked material, conflict, review, private handoff |
| Admin and settings | owner_page, admin, settings, reader_settings, intelligence | Reader and owner, preferences, denied, unavailable, sign-out |

A concept that lacks a shipping action belongs to an explicitly marked experiment. A hypothetical voice editor, simulated AI results, generated character images or remote session do not prove live service availability. Keep production role checks, AppFlowy, storage and network boundaries intact. A review selector chooses a synthetic fixture only.

## Change a component once

- Start with the feature in reader. A screen owns composition and transient keyboard, scroll, animation and focus state. Keep repository and session lifecycle outside visual components. Prefer feature controllers and immutable values over a global observable.
- The shell owns tab retention, Back and routes. WorkspaceFrame owns layout. SettingsHeader and the account menu belong to settings. SearchRoute owns the active query, revision and return target. LibraryTab keeps the grid mounted while searching.
- The public kit exports tokens, motion, tones, access preferences, typography, materials, press behavior and actions from ui. Use the shared cover layout and image lighting. Supply cover art from the caller. A display preset sets constraints, never permissions. Explicit TV input wins over window width.
- Data adapts the generated client. Domain code may consume generated schema values and pure wire values. It has no transport, UI or platform dependencies. Flutter platform integrations stay behind the application boundary. Review tooling must never be imported by a shipping entry point.
- Keep accessible labels and keyboard paths when changing a widget. Prefer the existing named actions and focus behavior. Test resize with live state, larger type, reduced motion, light, dark and contrast settings. Test an unavailable action as well as a successful action.
- Use hot reload for presentation. Reset scenarios to test initializers, loading and state recovery. Run focused checks while editing, then combine validation for the batch. Keep private captures, books, profiles and all release signing material out of version control.

## Device matrix

Use the twelve [display definitions](../../apps/flutter/lib/presets.dart) as the source for layout sizes. Cover phone portrait, small Android, phone landscape, iPad portrait and landscape, Android tablet portrait and landscape, small and large landscape, desktop, narrow web and TV. Check the directional remote independently of pointer, keyboard and touch. Preserve the user's place across resize. Simulated insets and browser keyboard events cannot establish physical-device latency, microphone behavior or accessibility hardware support.

## Review a change

Run `tools/dev/flutter-review dev 'display=web&scene=home'` to edit the reader directly in Chrome on loopback. Press **r** to hot reload a presentation change, or **R** to restart initializers. Resize the browser to inspect adaptive behavior. The display parameter sets the input class and insets. The full Studio frame also applies exact logical dimensions.

Run `tools/dev/flutter-review build` once to assemble the interactive workspace, then `python3 -m http.server 19782 --bind 127.0.0.1 --directory apps/flutter/build/review`. Open [Studio](http://127.0.0.1:19782/#display=web&scene=home). When only the review shell changes, `tools/dev/flutter-review assemble` reuses the compiled reader. The private review host is a separate explicit deployment. Never point Studio at a reader installation.

- Choose a screen, then change display. Resizing among touch and desktop presets normally preserves the mounted reader. Crossing the phone boundary on Contents or Page display reopens the requested sheet with the correct layout. Entering or leaving TV starts a separate display session. TV uses the display API allowlist, its own keyboard handling and its own player controls.
- In **Live**, use the reader directly, or choose a journey and press Play. Steps activate application controls and check resulting widgets. Pause between steps, take over with a pointer or key, or reset. The main journeys start with the standard library. Step forward to inspect one interaction at a time.
- Open **Gallery** to compare the chosen entry screen or replay a guided step. Studio paints one reader at a time and retains small images, so twelve Flutter engines never compete for memory. Select a thumbnail to interact. Browser performance and safe areas are simulations.
- Select **Capture**, change appearance, type size or screen, then **Compare**. Choose side by side, wipe or difference. References stay in this tab per display. Discard or reload to clear. **Copy link** shares the starting screen, display, library, accessibility choices, selected journey and completed step. Reopening the link replays the required interactions. Unscripted navigation and the exact playback clock are local. It never includes draft text, a screenshot, a session or a real account.
- The kit catalog uses the same actions, typography, focus, motion and surfaces as the reader. Try the Paper and High contrast settings. The component catalog sits alongside reader journeys because a component alone cannot demonstrate tab state, reading position or Back.

### Why a small review host

[Widgetbook](https://www.widgetbook.io/) is suitable for isolated widget variants. The central requirement here is controlling a full production Flutter application, its own Navigator, the TV focus chain, and one application session across resizes. Studio keeps the controls outside that tree and uses Flutter's own hot reload. This avoids a second application shell, theme, router and code generation pipeline. Reconsider a standalone component workbench if the catalog needs independent distribution.

Studio starts ReaderApplication with a mock HTTP client and disposable device settings. No account bootstrap, remote socket, provider, real reading origin or host credentials are needed. The only permitted review origins serve synthetic assets. Do not enter personal data. New scenarios belong in lib/studio/catalog.dart and fixtures belong in lib/studio, never in a shipping widget. Use explicit empty, slow startup, retry, offline flag, missing art, long title and restricted capability fixtures for the states they affect. An offline flag simulates the library response only.

## Review independent accounts

Open [Sign in](http://127.0.0.1:19782/#display=phone&scene=signin&state=independent) and choose **Reset password** or **I have an invitation**. Use disposable values only. Check the recovery receipt and the [reader without a source](http://127.0.0.1:19782/#display=phone&scene=home&state=independent). Open Notebook, return and sign out. TV uses pairing. Studio simulates credentials and never needs your real server. Use the [isolated account check](../v2.0/platform/independent-accounts.md#reproduce) for the real authentication protocol.

## Inspect a workflow

### Start on a phone

For the full iPhone review, select **iPhone** (402 × 874), **Home**, the standard sample and **Study one chapter**. Press **Play**. All 36 steps use the same book. Use **Next step** to compare the unsent question at steps 4, 8, 29 and 33. Narration should start only at step 23 and pause when the question returns at step 29. The saved note and unsent question are separate. The tour discards the question at step 35 and returns to the same shelf. See the [chapter review](studio-review.md#iphone-chapter-continuity).

Choose **iPhone** (402 × 874), **Android phone** (360 × 800) or **Phone landscape** (874 × 402), **Home**, the standard sample and **Read from Home**. Press **Play** to follow a book from the shelf to a chapter and into Listen. The tour starts playback explicitly, minimizes to Details, scrolls Home, reopens the player, reverses a pull and returns paused. Use **Next step** to stop and inspect a transition. Switching among the phones, both iPad orientations and the portrait Android tablet retains the current step. The gallery opens the starting screen on displays without this tour.

To judge [cover colors](studio-review.md#iphone-cover-color-and-playback) on the 402 × 874 iPhone, start **Read from Home** in Dark with the glass material. Compare Home and Details to step 8 in Listen. Use **Next step** for step 9 and wait a few seconds. The light should drift behind the jacket. Compare the paused player at step 15. With Reduce Motion, the chapter clock advances against a stationary background. Try the blue, red and cream covers in Continue Reading to check how each changes the light.

For [Book Details and the Mini Player](studio-review.md#iphone-book-details-and-mini-player), choose **iPhone** (402 × 874), **Book details** and **Explore the book**. Press **Play**. Watch the jacket move behind the top controls, then look at the color behind the chapter rows. The second step returns to the cover. When the tour finishes, pull up on the Mini Player, hold it midway and drag it back down. Try again and release halfway to open Listen. The same chapter should still be paused.

On the iPhone, pause the tour at **Scroll to Recently Added**. Tap the left destination to restore the tabs. Drag between tabs and release over a new destination. A cancelled drag should keep the current screen. Reopen Listen and hold the chapter track. The time should follow your finger while playback stays at its original position. Release to seek once or cancel to leave playback alone. Repeat with Reduce Motion on. Use the [phone comparison notes](studio-review.md#iphone-navigation-and-chapter-scrubbing) to check the intermediate frames.

For the 402 × 874 **iPhone** choose **Author** and **Large library**, then press **Play** for **Explore a large catalogue**. Filter Mae Linden’s 58 books down to The North Line. Compare the warm background for the current book in step 3 with the cool one for the next volume in step 6. Check the color beside the tabs and below them. Steps 7–9 show the information sheet, chapters and the selected volume in context. Back should keep your place in the series and preserve the author filter. To try this by hand, scroll down through the author’s shelves and tap the magnifier to return to the filter. All jackets and book data are samples.

On **iPhone** at 402 × 874, select **Search** and press **Play** for **Find a book by author**. Follow Mae Linden to The Harbour novels. Step 7 opens the current book from the cover stack. Step 9 opens the first volume from its row. Compare the gold and teal light of The River Gate with the blue light of The Last Light. Pause on either book and drag the cover past the Back button to inspect the chapter list. Back returns through the series and author to the same matches. The last step clears the query while keeping Search open. Try the edge gesture by hand on the series page. Reverse the swipe before release to keep the series open. A full swipe should reveal the author without moving the tabs.

On the same iPhone choose **Ask about a book → Recap and test yourself**. Press **Play**. The recap arrives as an answer in the chat. The tour opens its passage, returns to the same chat, asks for a quiz and answers the first question. To see what a reader without an AI account gets, set **Library** to **No AI account**: the page says so and offers to connect one. The [earlier recap player](studio-review.md#iphone-recap-and-quiz) is no longer part of the app’s Ask page.

On the 402 × 874 iPhone, run **Explain selection → Keep a question open**. Look for the blue sentence about the river above the sheet. After Save, compare the sentence and your unsent question with the view before you opened the note. Minimize Ask and check that the page returns to its original position.

For a [manual selection check](studio-review.md#iphone-passage-and-note), open **Page** and hold a single word inside the gold highlight. Tap **Ask**, then the pencil next to Close. Only that word should appear in the new note. Try **Explain** on a lower line, pull the sheet down partway and reverse direction before releasing. Pull farther to minimize. The page and draft should stay together.

To [review voice](studio-review.md#iphone-voice-and-return), play **Voice preview → Talk about the crossing**. Then open **Explain selection**, type a question and leave it unsent. Tap **Selected passage → Talk**. Tap the microphone twice to start and interrupt simulated speech. Swipe down to return to the draft. Studio keeps the microphone off.

For the 402 × 874 iPhone choose **Sign in → Recover sign-in** and press **Play**. Leave the fields empty. The sample rejects the first request, reveals **More sign-in options**, switches methods and shows how to add and remove an invitation. From owner sign-in, swipe a short distance from the left edge and reverse. A full swipe should bring the reader form back without a flash. Never enter a real password, key or invitation into Studio.

In **Read and listen**, compare steps 4 and 18. The same jacket should appear to the left of the first result when returning from Home. See the [return review](studio-review.md#iphone-sign-in-and-search-return).

Play **Notebook → Organize notes** on this phone. When returning from Highlights, [check the covers](studio-review.md#iphone-notebook-covers) as the list first appears. They should remain visible throughout the transition.

Open **Listen** on the portrait iPhone. Tap **1×** and choose **1.5×**. The chapter time should change while the player stays paused. Open **More → Sleep timer** and use the back arrow to return to the actions. Select **15 minutes**. Tap the moon in the center below Play to confirm the check mark, then turn the timer off. Tap outside More over Play to dismiss the menu. Playback should still be paused. At double text size the speeds use a vertical list.

In **Phone landscape**, check that Listen folds toward the player beside the tabs. Try cancelling a downward pull and swiping up from the jacket. In **Page controls**, change to Focus, adjust speed and return to Page. Open a selected passage, ask a follow-up and minimize it. The page should reclaim the full width. **Open** brings back the draft and its source. Entering text gives the conversation room above the keyboard. **Catch me up** shows the recap beside its evidence. Try both swiping and using the previous and next buttons.

To check the narrow phone by hand, tap Search and enter `Mae`. Open the author, go back to the results and clear the query. The same text field should still have focus. Open **Quiz answer** and check that the reply and the next question fit at both sizes. The [review record](studio-review.md#360--800-portrait-phone) separates design comparisons from browser checks.

### Review the portrait iPad

Select **iPad portrait** (834 × 1194), the standard sample and **Home**. Start **Read from Home** to follow the same sixteen steps on a taller page. Compare the position of the jacket while moving between Home, Details and Listen. Pause the tour and test a short pull, a complete dismissal and expanding the player from its jacket. Keep the reader paused until you choose Play.

- From **Library**, play **Navigate without losing your place**. The sidebar floats over the book. Try closing it with a sideways flick or a tap outside it. The content should retain its width and position. Choosing a destination closes the panel.
- From **Page controls**, enter Focus and open X-Ray. From a selected passage, expand the answer, type a follow-up and minimize. Reopen it and check that the draft and citation survived. Talk uses a silent sample.
- In Notebook, choose a note and open the editor. Hide and show the list, edit the draft and go back to the source. Try rotating with the note open. Keep text selection and keyboard behavior on real devices as separate checks.
- From the account menu, play **Explore the account menu**. Open **Settings** for **Review tablet preferences**. Both use the two-column workspace. The longer phone preferences tour has its own layout and steps.

The portrait design kit supplies composition and spacing. The recorded iPad interactions in Books, Music and TV use landscape. Compare the order of actions and the movement of the controls across those references. A missing portrait capture remains an open comparison.

### Review the landscape iPad

Select **iPad landscape** (1194 × 834) and **Home**. Play **Read from Home**. Watch the jacket stay centered as the controls change, then follow it down to the compact player. Return to the shelf, expand the player and reverse a pull. The transport should keep one playback position throughout.

- In **Library**, play **Navigate without losing your place**. The sidebar shares the display with the shelves and stays open when you choose Home. Use its navigation button or flick toward the leading edge to collapse it. Over Details it floats so closing it preserves the book.
- In **Page controls**, try dragging a two-page spread partway and reversing it. Turn forward and back. Enter Focus, inspect X-Ray, change speed and start playback explicitly. Open a PDF or scan to compare **Fit width** and **Fit page**. The first view shows the whole original page.
- From **Explain selection**, play **Keep a question open**. Expand the conversation, reduce it, then minimize and restore the draft. The book and the answer share space while docked. Open the cited selection and save a note. Check the same passage on return.
- From **Ask about a book**, compare the book and study actions with the exploration list beside them. Follow a recap, open its evidence and try the quiz. In Notebook, collapse the list, edit, undo, inspect a revision and return to the source.

Use the [landscape review record](studio-review.md#1194--834-landscape-ipad) to distinguish direct kit pairs, Apple interaction references and comparisons with the previous implementation.

### Review the portrait Android tablet

Choose **Android tablet** (800 × 1280), **Home**, the standard sample and **Read from Home**. Check the space between the tabs and cover, open the book, follow the jacket into Listen and return to the same shelf. In **Library**, try a sideways flick to dismiss navigation. The shelf should stay in place under the panel.

- Open **Contents**. The first stop should fit a short list of chapters. Pull up to see more, try bookmarks and dismiss the sheet. In **Display**, select **Pages** and swipe the sheet down. Tap the page to show controls. Try reversing a page swipe before lifting your finger, then complete one. Only the completed swipe should turn the page and clear the controls.
- In **Explain selection**, compare the temporary blue underline with the saved gold highlight above it. Enter a follow-up. Cancel a drag, minimize the answer and bring back the draft. Closing the conversation should remove the underline.
- Open **Ask about a book** and follow the recap into its evidence. In the note editor, start writing with the list out of the way. Try the sidebar button to bring it back, then hide it and undo an edit.

The [portrait tablet record](studio-review.md#800--1280-android-tablet) describes the reference material and remaining checks. Narrow web uses pointer controls at the same width where a resized touch tablet retains the portrait reader.

### Review the landscape Android tablet

Choose **Android landscape** (1280 × 800) and **Read from Home**. Keep an eye on the cover as the book opens and Listen collapses. When you return to Home the same book should still be centered in the available space.

- In **Library**, play **Navigate without losing your place**. Home shares the screen with the open sidebar. Collapse it and check that Search returns to the same shelf. Open Details and dismiss the floating sidebar without closing the book.
- In **Ask about a book**, play **Recap and test yourself**. Open the cited passage and return to the recap. The quiz and its reply should continue in the same chat.
- To try a rotation, ask for a recap, then switch to the portrait Android tablet and back. Repeat with an answered quiz question and a draft passage question. Use the same running session.
- In **Page controls**, reverse a turn before release and try a full turn. In **Chapter debrief**, check that you can save a passage or return to the book without opening another menu.

The [landscape Android record](studio-review.md#1280--800-android-landscape) lists the comparison sources and gaps.

### Review the small landscape tablet

Choose **Small landscape** (1024 × 600) and play **Read from Home**. Look for the book to stay centered as Details opens. After Listen docks, scroll Home and reopen the player. Pause and return to the same shelf.

- In **Book details**, play **Explore the book** or tap the author's name. Follow the series heading. Compare the reading position with the volume list. Pull the top of the sheet down to return to the author and tap outside to return to the chapter list.
- In **Page controls**, turn a spread and tap to bring back the tools. Open **X-Ray**, visit a person and return to the same passage. Start a follow-up in **Explain selection**, minimize it and check the draft when you reopen it.
- In **Ask about a book**, press the plus button and choose **Catch me up**. Send the request, open the passage under the answer, then return and try the quiz.
- Switch to **Highlights** and check the single heading above search. Try **Home** with 200% text and confirm the reading position wraps above Resume.

The [small tablet record](studio-review.md#1024--600-small-landscape) separates touch behavior from a desktop browser at the same width.

### Review the large landscape tablet

Choose **Large landscape** (1366 × 1024), **Home** and **Read from Home**. Press Play to follow the centered jacket from the shelf to Details, into Listen and back. With the player open, pull down partway and slide back up before lifting your finger. The same chapter should still be playing.

- Tap the author in **Book details** and open the series. Compare the book in front of the stack with the highlighted volume. Pull down once to return to the author, then tap outside to return to the same chapter list.
- Open **Page controls**. Check the space between the two pages, then change the margins and turn back a page. The chosen margins should take precedence.
- Choose **Listening chapters** and play **Choose a chapter while listening**. Check Bookmarks, return to Chapters and select the second chapter. The player should recenter and stay paused. Reopen Contents to verify the highlighted chapter, then close the list.
- In **Ask**, type a question and erase it. The shortcuts should disappear and return without moving the input. In **Explain selection**, try minimizing a draft and reopening it.
- In **Notebook**, follow the Recent Notes heading down to the covers, select a note and open its source. Return through the editor and try a revision.

The [large tablet record](studio-review.md#1366--1024-large-landscape) describes the comparison and rotation checks.

### Review the desktop browser

Choose **Web** (1440 × 900), **Home** and **Read from Home**. Press **Play** to watch the full trip. Click inside the reader to take over with a mouse and keyboard.

- Click the right arrow on Continue Reading. The left arrow appears once there is a way back. Open the featured jacket and press Escape. Check both the centered jacket and the horizontal position of the shelf.
- Open Search, type a name and press Escape. Open navigation beside Home and press Escape again. The book should stay in place when you return. Use **Library → Navigate without losing your place** to try the separate navigation panel over Details.
- Open **Page controls** and compare the spread against the reader kit. Hide the controls and use Page Down and Page Up to read and return. Choose **Listening chapters** to check that the queue opens beside the player. Click the handle to minimize and the small jacket to expand.
- In **Ask**, try **Prepare a question**. In **Notebook**, run **Organize notes**, search for a tag and open **Notebook tools → Practice all**. Leave the review and return to the note.

The [desktop record](studio-review.md#1440--900-web) separates pointer and keyboard checks from simulated touch.

### Review the narrow browser

Choose **Narrow web** (600 × 760), **Home** and **Read from Home**. Press **Play** or take over inside the reader.

- Follow the jacket from Home into Details. Open a chapter, choose **Reading mode → Listen** and press Play. Minimize and return to Home. Scroll until Continue Reading is at the top, reopen the player and close it. Check that the same books remain in view.
- Move the shelf with an arrow, open a book and press Escape. Open navigation, then dismiss it. Neither visit should move the shelf. Try Search with a keyboard and use Escape to return.
- In **Page controls**, open the mode picker above the dock. Try X-Ray, then close it and return to the same passage. With the controls hidden, use Page Down and Page Up to read and return.
- In **Ask**, type a draft, choose a book and check the chapter limit above the input. Visit Chats and return, then remove the book. The draft should remain. In **Notebook**, follow a note to the passage and back.

The [narrow browser record](studio-review.md#600--760-narrow-web) distinguishes the 600-pixel layout from the tablet and desktop layouts.

### Review the TV

Choose **TV** (1920 × 1080), **Home** and **Read and listen**. Press **Play**. Follow the search result into the book. Check that the chapter stays in place when the dock appears and the player waits for Play. On the return to Home, look below the focused shelf. The title and author should clear the small player. Reopening it keeps the same book. The remote focuses Minimize where a phone would reverse a pull.

For a manual pass, start at Home with the Home tab focused. In the simulated TV use the arrow keys, Enter and Escape. On a remote, use Select and Back.

1. Press Down and select Resume. Select again for the page controls. Move left from Contents to expand the modes and left again to Listen. Select it. Check the centered Play button before starting audio.
2. From Play, press Down twice to reach the modes. Move right four times to X-Ray on the standard sample. Select it, then select a person. Go back twice. The first press returns to the guide and the second restores focus on X-Ray above the same chapter.
3. Try **Focus reading** for speed changes and the black playback view. Use **Revisit a note** to follow a saved note to its passage. Private editing and administration require a personal display.
4. In **Ask about a book**, select **Ask about The River Gate** and type a recap or quiz request. Check that focus reaches the answer and the follow-up box, and that the answer names its chapter.
5. Open **Sign in** and try **New code**. The disposable pairing screen uses a sample address and cannot link a real device.

The [TV review record](studio-review.md#1920--1080-tv) separates browser input and recorded motion from physical remote qualification.

### Phone controls and account settings

Select a phone and the standard sample. Opening **Page display** selects **Adjust the page**. Press **Play** to switch paper tones, preview the type settings, return to the book and reopen the panel.

On the 402 × 874 iPhone, this tour has 13 steps. Compare Newsreader and Inter at steps 3 and 4. Watch the line spacing change on the same passage at step 6. Step 10 scrolls down to the reset action while the preview stays still. Step 11 restores the sample device defaults. **Back** keeps the adjustment and returns to Display. **Done** closes both panels. For a manual check, open Page layout and choose Line spacing → Custom. Move the slider, then pull down on the heading to return to Display.

Opening **Contents** selects **Find a chapter**. Play visits Bookmarks, returns to the chapter list, dismisses it, brings back the controls and reopens Contents. The first action uses the sheet already in view. Use **Next step** to stop on an intermediate state and **Copy link** to share it.

Opening **Notebook** selects **Organize notes**. Play opens the menu, selects a note in place, finishes selection, opens Highlights, returns, searches and cancels. Take over and long-press an editable note to bypass the menu. **Revisit a note** and **From passage to note** remain available in the journey picker.

Opening **Open a note** selects **Review and trace a note**. Play switches to Practice, reveals the answer, resets the prompt, opens the source, returns, filters by tag, clears the filter and reopens the original note. In manual review, slide across the Note, Explain and Practice control. Lift to select or cancel the gesture to leave the current tab alone.

Opening **Ask** selects **Prepare a question**. On a phone, Play opens the book chooser, writes a question about the suggested book, checks the model, returns to the draft, visits the Chats tab and comes back. In landscape it uses the plus button and the history drawer. The tour leaves the draft unsent. Take over to change the book, remove its context, pull either chooser down or drag the history drawer to the left. A short drag springs back. The waveform appears when dictation is available. It enters text in the composer and does not start a live voice session.

Opening **Account menu** selects **Explore settings**. The 11 steps open Quick settings, return to Account and open the full Settings sheet. The tour visits Theme & text → Text size and Notifications, closes each without changing anything and returns to the shelf. To try a change yourself, select a size in Theme & text and check the preview above it. For manual review, use the bell for Inbox and the sliders for Quick settings. Try a short swipe to the right inside Quick settings, then a long one. Open Settings and select Theme & text. Swipe from the leading edge to return, then pull down on the Settings heading to dismiss. Check that an interrupted gesture keeps the current page.

Open **Settings** on a phone preset with the standard reader and press **Play** on **Review preferences**. The 17 actions visit Account, Theme & text, AI & voice, Notifications, Library & downloads and Help. In Help the tour switches from Idea to Problem and returns without sending anything. It leaves every preference unchanged. It never sends an alert, starts the microphone, selects a file, links an account or signs out. Pause to review a page or use the step controls to replay an interaction. [Settings on a phone](../v2.0/platform/phone-settings.md) says what belongs on each page.

On a standard phone sample, **Settings → Review forms** runs a second, independent 17-step walkthrough. Start with Play or use Next to pause at a particular form. The walkthrough visits Account → Your data, three export formats, the Forget a book confirmation and an empty Kavita form. It cancels the confirmation, skips Download and leaves the account unlinked. Use sample data only.

To compare an unmet goal with a completed one, open **Account menu → Reading activity → Reading goals**, set a daily target above 18 minutes and tap the checkmark. Set it below 18 to see the completion animation. Clearing a field removes that goal. The standard sample stores this change in memory for the current reader instance. Reload to reset. The cross closes a draft without saving. The same controls stay at the top of the sheet while its fields scroll above the keyboard.

For switch motion, open **Theme & text**. Press and drag **Reduce transparency**, reverse the drag, then release it on the original side. The setting should stay unchanged until release. Try a short vertical scroll starting on the thumb. The page should scroll without changing the setting. The Chromium motion check drags the switch on and off in the sample session. In the private comparison viewer, select **Settings** to inspect each destination alongside its earlier layout and **Accessibility** to inspect the switch.

For the phone owner walkthrough, choose **Sample owner** under Environment, open **Administration** and play **Review Your server**. Its 22 actions open each page of Your server and of Advanced, and back out without applying changes. Tablets and the web keep **Review administration**, whose 26 actions also inspect the invitation form, key expiration and offline storage choices. For the route a signed-in owner takes, open **Settings** and select **Your server**. Back should bring you to the same row. Switching to a regular reader removes the owner tour. A TV cannot use it.

For manual review, use invented information only. **Devices** opens with a sample TV. Tap its name to play or pause the simulated session and save a note on the displayed passage. Disconnect it and use `DEMO0001` to review and approve the pairing again. Check that a different code fails. This never contacts a physical TV.

In **Sample owner**, try creating an invitation and revoking a sample key. Studio uses a reserved example address and displays an unusable demonstration value. **Install plugin** supplies a built-in example to the approval screen. Approve, disable and remove it, or deny the pending request. No file is selected and no code runs. The example registry is local to the sample. Reload the canvas to reset these changes.

Opening **X-Ray while listening** selects **Explore while listening**. Play changes the scope from Chapter to Book, opens Mara, returns to the list, dismisses X-Ray and reopens it from the player. Audio stays paused. Take over and pull the artwork down a little, release, then repeat with a longer drag. The first pull should settle without changing the scope. The second should return to the same player. The lower list scrolls independently.

These seven sequences apply only to the phone layouts. Other gallery entries show their own starting screen. For manual review, take over in the reader and try dragging the chapter sheet up and down, cancelling a mode change or changing type size. Replaying after takeover starts with a fresh sample.

### Read and listen

Open Studio and press **Play** on the default **Read and listen** journey. Pick a display to change the viewport. **Next step** advances once. Pause to inspect, or interact with the frame to take control. **Reset** starts a fresh sample. **Gallery** compares the same step on all displays. With an 18-step sequence, replaying every interaction for each thumbnail can take time.

| Steps | What to inspect |
| --- | --- |
| 1–5 | Open Home, Library and Search. Find the sample river book and open its details. There should be a single selected destination. |
| 6–10 | Read chapter one, reveal the controls, change mode and check that Listen starts paused. Play explicitly. The sample clock is silent. |
| 11–13 | Minimize, browse Home and scroll. On portrait phones the player settles between the current tab and Search. Tap the leading icon or scroll back up to reveal the other destinations. Wide layouts keep navigation above the book. |
| 14–16 | Expand, cancel a short pull and pause. On TV step 15 moves focus to Minimize. Try a longer pull manually or use the remote to minimize. Check that the book, position and playback state survive. |
| 17–18 | Return to the shelf and revisit Search. The query should remain. No transport should survive closing the player. |

Open **Environment** to compare **Controls → Frosted** and **Solid**. For a motion review open **Listen** directly or pause after step 14 with motion enabled. Choose **Player pull** at 25%, 50% or 75%, then **Rest** or **Slow replay**. These positions inspect the real transition on touch and pointer displays. TV uses directional focus. The link restores the completed step. Select the pull position again after reopening.

On **402 × 874**, try the reverse trip. Choose **Home → Read from Home** and pause after step 11 for the wide mini player or 12 for the compact one. In **Environment → Player pull**, go from 25% to 75% and back. Studio holds an upward gesture on the mini player. **Rest** cancels it. **Slow replay** lifts and returns to the dock. Advance to step 13 to inspect the downward pull instead. With the kit loaded and **Follow the journey** selected, the left image changes between the `expand` and `pull` series. The percentages describe finger travel. A timed still may show a different position. Leave the walkthrough paused and drag directly to test releasing at your own speed.

For the tab gesture, capture **Home** on the phone with motion enabled. In the private frame viewer, choose **Browse → Slide between tabs**. Check that the accent stays visible on both symbols and labels as the selection crosses from Home to Library, reverses from Search and returns to Home. **Replay samples** steps through positions at an illustrative speed. The private viewer accepts matching Music guides in `Guides/Music-iPhone-tabsHold.png` and the same naming pattern for Rest, Across, Library, Ask, Notebook, Search, Reverse, Home and Restored. A missing guide uses the matching earlier Studio frame when available. Leave the originals out of the application and Git.

The Studio host checks for the compiled tab shader before switching previews. New browser capture stamps include a separate shader digest ahead of the application hash. Use a fresh output directory if either changes.

For the timed comparison, capture **Listen** with motion on the phone in Chromium. In the private frame viewer, choose **Listening → Tap to expand** and press **Replay samples**. The four pictures use the test clock after tapping the mini player. The kit guides have their own clock. Stepping through **Lift** compares a held drag with those same guides. Live Compare labels the distance as **Finger travel**. Check the first letters of the title, the gap under the jacket and the moment the grip appears. Follow the same interaction using a real tap on the title at steps 11 and 12.

Useful fragments for a local Studio address are `#display=phone&scene=home&flow=Read+and+listen`, `#display=phone&scene=home&flow=Read+and+listen&step=13` and `#display=tablet&scene=listen`. A copied link with a step replays the sample from Home. A live resize within the same device role keeps the running reader. Crossing the TV boundary creates a new session.

### Compare against a design reference

See the [visual review record](studio-review.md) for screen coverage, local video, motion samples and remaining gaps.

Use **Environment → Load kit** to select one or more local PNGs. Name each file after its display and state, such as `phone-listen.png` or `tablet-home.png`. Use the identifiers from the Studio manifest. The additional reference names are `profile`, `xray`, `mini`, `playing`, `expand25`, `expand50`, `expand75` and `expand100`. The reference follows the selected destination or journey step. For free exploration, choose the exact state in Environment. Check the label before comparing a partial transition. A missing reference clears the picture and remains a review gap.

The browser holds accepted images as tab-local files. Their bytes, paths and names stay out of links, repository assets and the server. Discard clears the imported set. Capture replaces it with a local application screenshot. Keep personal material on the review workstation. Use synthetic images for automated tests. Neither file presence nor completion of a scripted journey establishes visual approval.

### Other workflows

In **Ask about a book**, open the saved conversation, inspect its chapter citation, then return to Chats. Try sending a follow-up or choosing a different sample model. Recaps, quizzes and their replies are written samples. The samples are illustrative and never contact an inference service. The conversations reset with the reader.

In **Revisit a note**, select the saved bridge note. TV goes to its passage, while personal screens show the note or its companion pane. Try **Finish a draft** with sample text, then use Save. Open **Revision history** to inspect the earlier version and use the restore confirmation. These actions run the real editor and history controllers against per-session data.

Open **Page**, reveal controls, then choose Talk on an eligible personal display. Speak plays a fixed exchange with a silent input and output. The text field also accepts a follow-up. Dictation supplies a sample question. Listen advances the reading cursor on a silent clock. No speech is recorded or sent. TV keeps the paired-display restrictions.

**Administration** requires the **Sample owner** library fixture. Starting on the admin route as a reader does not grant access. The fixture serves read-only examples, rejects administrative writes and never issues real credentials. Try the regular reader and restricted Ask state too. Real provider connection, authentication, device pairing and synchronization remain outside Studio.

## Verification record

### Navigation and listening review · #289

The shared reader and Studio use the same Flutter widgets. The Flutter 3.47.4 batch passed analysis, layer checks and 1,800 tests. All six journeys ran across the 12 Chromium presets. The new walkthrough checks 18 steps on 12 Chromium viewports, including playback state and monotonic position, presence of a single transport, and collapse on portrait phones. WebKit coverage includes the phone and landscape iPad presets. The workspace check covers comparison, gallery, restored links, manual takeover, solid controls and player inspection. A phone browser run used Play through completion and reopened step 13. The separate Wasm and JavaScript reader build passed `tools/verify household` with the isolated Rust server and disposable Kavita fixture on Linux x86-64. These checks do not qualify the release client on hardware.

The focused checks include a short and committed drag, compact bar restoration after a second minimize, tablet resizing and sidebar access, remote focus and select, teardown and opaque controls. Manual review cases include missing artwork and long titles, large type, contrast, reduced motion, paper, restricted Ask and intermediate player positions. See [the design plan](flutter-design.md) for acceptance criteria. Physical performance, screen reader traversal and visual sign-off remain open.

### Initial Studio baseline · #287

The first Studio review uses the beta client on the Flutter 3.47.4 toolchain. [Build and check commands](../../apps/flutter/README.md) reproduce these checks. Captures stay outside the checkout. There is no approved visual baseline yet.

| Scope | Evidence |
| --- | --- |
| Dependency graph | The analyzer fails on infos. Both shipping entry points and Studio must reach ReaderApplication. Neither may reach the old experiment tree. Reader builds exclude review sources and sample covers at staging time. |
| Flutter | 1,797 tests passed in the integrated batch. This includes the existing experiment tests. The component checks change and restore rendered pixels and exercise labelled actions at 150% type with motion disabled across all presets. |
| Studio browser matrix | Chromium rendered 23 catalog entries across 12 presets, including Components and the guarded destinations. Each of the five journeys ran on all 12 presets. The 23 steps per preset check routing, Back, playback and interactions. The suite guards the network boundary and saves optional local captures. |
| Browser input | The review includes a phone touch check, desktop scrolling and TV arrow-key paging. AppFlowy draft paste, multiline cursor navigation, undo, redo and composed input passed on the 11 personal presets in Chromium and WebKit. TV keeps private edits off the shared display. |
| Design iteration | Capture Dark, switch to Paper, compare, discard, and restore. The workspace checks also cover a 12-display Gallery, a journey link at step two, replay, manual takeover, presentation and accessibility controls. A local component edit and reversal each hot-reloaded in under 200 ms on the development machine. |
| Connected client | An isolated Rust server and a disposable Kavita fixture exercised the release web client. Page controls and Focus passed on the 11 personal browser presets. The Android ARM64 release package built locally. The browser TV preset uses display credentials from the fixture and exercises a separate focus path. |

The first capture pass exposed intermediate cover placeholders and a slow WebKit gallery. The capture path now waits for book art on standard browse screens. The temporary Gallery renderer stays inside the viewport, inert and visually hidden. The focused reruns cover the affected screens. The page checks exercise continuous scrolling and verify the offset, and inspect pixel variation so a short word on a black Focus canvas remains valid.

### Send useful feedback

Choose a screen and display, or play a journey and pause after the interaction. Use **Copy link**. In a review, include the link, what you did next, what you saw and what you expected. Use a private channel for a link on a private network. For public issues, share only the fragment after the hash and the synthetic steps. Describe the input method and whether this happened in the frame, in a connected sample, or on hardware. A link restores reproducible input, never a private draft.

Start a design change in the owning reader widget, hot reload it, then compare the affected presets and interactions. Keep new domain rules in tests outside the visual comparison. Rebuild the connected sample when changing a platform integration or an API boundary.

### Limits

Studio exposes real reader surfaces, plus a kit catalog. It does not recreate every historical idea as a product feature. See the [archived prototype](../../apps/flutter/lib/experiments/README.md) for unshipped rich documents and other concepts. Sample accounts cannot manage a real installation. The tests do not establish native rendering speed, physical remote or microphone behavior, assistive hardware support, live inference or synchronization. WebKit uses a CPU fallback in the review build. Validate those cases separately before distribution.

### Interaction recovery on the phone

Use the standard 402 × 874 iPhone first. Verify the button, the opening frames, the destination, cancellation, selection and the state on reopening. Compare the relevant Apple Music, Books and TV captures privately. Check reverse gestures, large text, keyboard insets, reduced motion and opaque surfaces before adapting the same controls to the remaining presets. A successful scripted navigation check alone cannot establish visual acceptance.

Each fresh Studio library starts with disposable state. The five book shortcuts in Ask use excerpts from the synthetic chapter. My notes can read the sample reader's own notes only. Recent activity starts empty because no real model runs. Change privacy, reopen and check it, then add and remove a bookmark in Page, Listen, PDF, Comic and Scan. Verify the saved PDF excerpt contains words from the page. In the owner sample, check library order, reader linking, Home themes, freeze, settings, feedback and the job states. Retry and cancel act on sample rows only. Reset the scene to discard changes. These checks require no credentials and provide no evidence of live provider operation or server administration.

## Music while reading

These scenes open the reader's own music screens ([how music works](../v2.0/platform/background-music.md#in-the-app)). `lib/studio/music` answers for the server with made-up albums, painted covers and a silent player, then presses the buttons a reader would.

Open the reader build with one of these scenes and a `step`, for example `flutter/index.html?display=phone&scene=music&step=picker`. Add `theme=paper&page=paper` for light and `scale=2` for 200% text.

| Scene | Steps |
| --- | --- |
| `musicBook` | The row in the book's panel |
| `music` | `picker`, `search`, `nothing`, `album`, `chapters`, `select`, `choose`, `reading`, `card`, `speaker`, `places`, `bare`, `gone`, `emptyReader`, `emptyOwner` |
| `musicFolders` | The owner's page, or `add` to choose a folder |

`bare` is a source with no pictures, artist, next track, volume or speakers. `gone` is a speaker that stopped answering.
