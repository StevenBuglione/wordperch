# Owner checks

What's left on issues where only the owner, or a physical device, can finish the check. One line per check, grouped by device. Use synthetic books and accounts.
Tick the box on the issue when a check passes, and remove its line here. A failure becomes a bug issue.

## Household host

- #208 (Turn on real AI providers in the household install): Run `tools/release/household ai --providers claude --claude-program <path>`, then `./tools/release/household update --wait`.
- #208 (Turn on real AI providers in the household install): Check the update prints no "AI stays off", the server lists Claude, and `agents/<build>.env` exists.

## iPhone

- #113 (background music): Play music, start Listen, then start and end a call, and let the music go on. Do it twice. Each one is heard at once, the app never stands still, and the music comes back by itself.
- #312 (Define the shared A2UI card catalog and qualify the Flutter renderer): Listen to the five story pictures with VoiceOver, about five minutes. Use a synthetic or public-domain book. Everything should be said once, in this order, and nothing should be said as just "button" or "image".
  - **In the chat, any one picture (30 seconds).** One button that says the picture's words. Double-tap it: "Close", then the same words, then the chapter as a button, such as "Chapter 2".
  - **In a live conversation, the passage (30 seconds).** The words, then the quote as a button with the hint "What is happening here?".
  - **The book's edge (90 seconds).** The words, then each name as a button with the hint "Tell me about …", then "Chapters" as something you can adjust. Swipe up and down: it moves by a chapter and says its number and title.
  - **The ties between people (45 seconds).** Each person as a button with their detail and the hint "Who is …?". A name that is still hidden says "A name left out" with the hint "What belongs here?", never the name.
  - **The place (30 seconds).** The line from the book, then each place as a button with a hint.
  - **The count (45 seconds).** The line, the number, what it counts, and what one point stands for. If it has a dial, that can be adjusted by swiping up and down.
  - **Turning back (30 seconds).** On a picture in the conversation, the actions offer "Earlier picture" and "Later picture". While the voice speaks, the picture's area is a button called "Interrupt".
- #31 (Audit and refine Intelligence interactions, motion and accessibility across screens): With VoiceOver, walk Explain, Ask, Word, X-Ray, Recap, Quiz and the AI account sheets. Check what's announced, and that closing a sheet keeps the reading place.
- #31 (Audit and refine Intelligence interactions, motion and accessibility across screens): Swipe a sheet down to close it, and confirm nothing starts playing by itself. Do the same on a tablet.
- #55 (Start, interrupt and end a voice conversation from the reader): With VoiceOver, check the Talk status announcements: ready, answering, stopped and connection lost.
- #63 (Turn a selection in Notes into a reviewable OpenUI suggestion): In Safari with VoiceOver, run select, Suggest, reject, apply and undo on synthetic notes.
- #74 (Apply one dismissal and safe-area standard to every reader sheet): In portrait and landscape, open Display, Contents, Translate, Notes and a report draft. The keyboard should clear the field, the sheet should reach the bottom edge, and rotating mid-draft should keep the text.
- #74 (Apply one dismissal and safe-area standard to every reader sheet): Check the same sheets with large text and Reduce Motion. Repeat on an Android phone.
- #75 (Set a measurable visual and motion standard from shelf to reader and back): With a release build, capture a tap and an edge swipe at 120 Hz.
- #75 (Set a measurable visual and motion standard from shelf to reader and back): Check that text stays legible over a varied set of covers, with Reduce Transparency on and off.
- #93 (Cache books offline on the server and on devices): While reading from the server, check the current book and its next chapter are kept on the device automatically.
- #99 (Curate a dynamic, seasonal Home from the library): Check a themed row, its "Why this row" line, and which row leads after Continue reading.
- #100 (Let readers borrow books from another household reader's library): Check the Borrowed row, a borrowed book's page and the Lend sheet.
- #102 (Add swipe-to-go-back on phones and tablets while keeping the back button): In a book, a series and Settings, check the edge swipe follows the finger over the page below, returns when let go early, goes back after a third of the width or a flick, and doesn't fight iOS's own gestures. In the reader, check it does nothing. Repeat on an iPad.
- #102 (Add swipe-to-go-back on phones and tablets while keeping the back button): With VoiceOver, check the back button.
- #157 (Use OpenCode as the sandboxed harness for API keys, OpenRouter and eligible subscriptions): After the first household update after build 221, open Settings → Intelligence → OpenCode → OpenRouter. Add a key with a small credit limit. Check OpenRouter verifies it first, a refused key isn't kept, and Free models only starts on.
- #157 (Use OpenCode as the sandboxed harness for API keys, OpenRouter and eligible subscriptions): Before accepting, run Explain with the key, and check "Accept how OpenRouter's free models use your text…" shows and nothing is sent. Open the disclosure, read its words and accept. Check the page shows the server's time.
- #157 (Use OpenCode as the sandboxed harness for API keys, OpenRouter and eligible subscriptions): Run one free Explain on a synthetic book with `meta/muse-ember-1.1:free`. Check the answer quotes the passage, the receipt shows OpenRouter at USD 0, and OpenRouter's activity page lists one generation at USD 0 from the `meta` endpoint.
- #102 (Add swipe-to-go-back on phones and tablets while keeping the back button): In mobile Safari, check that an edge swipe and back and forward each move one step, and that our page doesn't play its own movement after Safari's.
- #103 (Keep each tab's place and make tapping the active tab return to its root or top): With VoiceOver, check that a book opened in Library is still there, where you left it, after a look at Home, that tapping the current tab says "Library, top", that tapping it from a book's page goes back and says "Library", and that swiping back works from a tab's root.
- #155 (Connect each reader's own Claude plan from Settings and the QR handoff): On a disposable library, not the reading install, turn on Admin → AI and X-Ray → "Allow readers to connect their own Claude plan". Then sign in to Claude from Settings with your own plan.
- #155 (Connect each reader's own Claude plan from Settings and the QR handoff): Run Explain with Claude on an approved highlight, cancel one mid-run, check a private book isn't offered, then sign out of Claude.
- #196 (Finish household setup: the second reader, hidden or expired access, and the TV handoff): On a disposable household, not the reading install, open an invitation link as a second reader, make their WordPerch account, connect that reader's own Kavita account and open a book. Note each step.
- #409 (Watch films from folders on every device): Play a film, move 10 seconds each way, turn on subtitles and lock the phone. Check the lock screen pauses and resumes it, and that Continue Watching returns to the same place.
- #409 (Watch films from folders on every device): In Library, open Films & Series and tap the clock. Check Watch History lists that film and a tap opens its page.
- #432 (Search the library from the Library page on every display): With VoiceOver, open Library, double-tap "Search your library" and type part of a title. The number of books is said by itself. Swiping right from the field goes through authors and series, then the books, then "Look for … in books, notes and chats". Words that aren't there give "No matches for …", said once.
- #376 (Build the new Home, Library, Search, Authors and Series on the phone): With VoiceOver, open Library, then Authors. Back, the sort button and the title come first. Touch the letters at the right edge and swipe up: each letter is said and the list follows. In a series each book is said once, with its number, and a missing one at its own place.
- #376 (Build the new Home, Library, Search, Authors and Series on the phone): On a server with [Robin's big library](../contributing/one-sitting.md#a-big-library-to-scroll-through), open Safari, flick through All books and Authors and drag down the letters. It follows your finger and nothing goes blank. Your own app stays as it is. This doesn't show how smooth the app is.
- #376 (Build the new Home, Library, Search, Authors and Series on the phone), optional: **This signs the app out of your own server and removes the books and recordings kept on that phone.** Do the same in the app. It never stutters, and `one-sitting frames` gives the numbers.

## iPad

- #75 (Set a measurable visual and motion standard from shelf to reader and back): With a release build, capture tap timing on the same journey.
- #103 (Keep each tab's place and make tapping the active tab return to its root or top): Check that selecting the current item in the sidebar behaves the same way.

## Android phone or tablet

- #31 (Audit and refine Intelligence interactions, motion and accessibility across screens): With TalkBack, do the same walk, plus touch gestures, 145% text and Reduce Motion.
- #45 (Ship repeatable beta updates with a clear support decision for each device): If the readiness decision needs it, record one in-place update on a real Android device.
- #55 (Start, interrupt and end a voice conversation from the reader): With TalkBack, check the same Talk announcements.
- #63 (Turn a selection in Notes into a reviewable OpenUI suggestion): With TalkBack, run the same flow on synthetic notes.
- #74 (Apply one dismissal and safe-area standard to every reader sheet): Check that system Back closes one layer at a time.
- #93 (Cache books offline on the server and on devices): Check Keep on this device and the Available offline mark on covers.
- #102 (Add swipe-to-go-back on phones and tablets while keeping the back button): On Android 16 or later, check a book, a series and Settings follow the Back swipe from both edges, and that Back steps through the app before leaving it.
- #102 (Add swipe-to-go-back on phones and tablets while keeping the back button): With TalkBack and Switch Access, check the back button.
- #103 (Keep each tab's place and make tapping the active tab return to its root or top): With TalkBack, check that a book opened in Library is still there after a look at Home, that the selected tab is announced, that tapping it again says "Library, top", or "Library" from a book's page, and that Back at Home behaves.

## Android TV (BRAVIA) with its remote

- #31 (Audit and refine Intelligence interactions, motion and accessibility across screens): Check the focus on Ask's Stop and on X-Ray, and that leaving a citation returns to the reader.
- #55 (Start, interrupt and end a voice conversation from the reader): Check focus moves into Talk, and Back returns it to the Talk button.
- #74 (Apply one dismissal and safe-area standard to every reader sheet): Check that focus enters a sheet and returns to its opener on Back, and that Back during a spoken note's save waits for it.
- #75 (Set a measurable visual and motion standard from shelf to reader and back): With the release APK, capture Select and Back on shelf, book and reader at 60 Hz. Record input-to-visible time (target 100 ms or less) and missed frames (target 0).
- #75 (Set a measurable visual and motion standard from shelf to reader and back): Press Back halfway through opening a book, and check focus and the reading place survive.
- #99 (Curate a dynamic, seasonal Home from the library): After a household update, check a themed Home row shows and the remote moves along it.
- #100 (Let readers borrow books from another household reader's library): On a borrowed book's page and in the Borrowed row, check "Borrowed from <name> until <date>".
- #103 (Keep each tab's place and make tapping the active tab return to its root or top): Check that selecting Home again keeps focus on the tab, and that Down reaches the featured book.
- #155 (Connect each reader's own Claude plan from Settings and the QR handoff): Check that Scan to sign in for Claude completes from the iPhone and the TV shows the account.
- #196 (Finish household setup: the second reader, hidden or expired access, and the TV handoff): Point the TV at a disposable server before its setup. Check Finish setting up on the web, finish setup in a browser, then Check again.
- #196 (Finish household setup: the second reader, hidden or expired access, and the TV handoff): On the pairing code, press New code and check the old code no longer works on the phone. Pair with the new code, and check Devices lists one TV.
- #409 (Watch films from folders on every device): Play a film with the remote, then pause and move it from the phone. Check picture, sound and subtitles, and that a film the TV can't play says what the file is.

## Web browsers (Safari and Chromium, production /reader/)

- #55 (Start, interrupt and end a voice conversation from the reader): In Safari, run the Talk flow: start, interrupt, Text only and End.
- #74 (Apply one dismissal and safe-area standard to every reader sheet): In Safari on a Mac, check that Escape and browser Back each close one layer.
- #75 (Set a measurable visual and motion standard from shelf to reader and back): Capture click and Escape timing in Chromium and Safari.
- #93 (Cache books offline on the server and on devices): Use Keep on this device, reload while offline, read, then reconnect. Check the book is in IndexedDB and the offline place syncs once.
- #157 (Use OpenCode as the sandboxed harness for API keys, OpenRouter and eligible subscriptions): In Admin → AI, check "Allow readers to connect OpenCode" shows on and fixed by the server's settings, with `meta/muse-ember-1.1:free`, and that Claude and ChatGPT through Codex are still listed beside it.

## Owner's accounts and decisions (no device)

- #45 (Ship repeatable beta updates with a clear support decision for each device): Decide and publish the 1.0 readiness record, with its open risks, their owners and recovery steps. The release itself stays deferred.
- #68 (Verify one OpenRouter Explain against the approved route and actual receipt): Decide whether the free-route Explain closes this issue. If not, approve a synthetic sample and spend ceiling for one paid Explain.
- #68 (Verify one OpenRouter Explain against the approved route and actual receipt): In OpenRouter's dashboard, check the remote key state and BYOK settings, and disable the "WordPerch free lab" key when the lab ends.
- #69 (Revisit Claude subscription support only if the eligibility decision changes): Review the five open points in `providers.md#claude-subscription`, then tick the last box.
- #69 (Revisit Claude subscription support only if the eligibility decision changes): Once the server has a Claude reader lab, sign out through it and check that the next Explain returns `claude_signed_out` in the sandbox.
- #69 (Revisit Claude subscription support only if the eligibility decision changes): At claude.ai, confirm remote revocation, retention and plan limits.
- #170 (Decide and build server-side ChatGPT and Codex providers): With a ChatGPT account on the workstation's rootless Podman, run the live sandboxed Codex qualification. Check the device-code output, that `auth.json` fits the vault's 8 KiB, the `web_search` and shell keys, how a refused token reads, that egress stays on OpenAI's hosts, and cancel.
- #170 (Decide and build server-side ChatGPT and Codex providers): With an OpenAI API key and an approved spend ceiling, run one live synthetic Explain through the key route.
- #170 (Decide and build server-side ChatGPT and Codex providers): Get or record OpenAI's answer about readers who don't run the server.
