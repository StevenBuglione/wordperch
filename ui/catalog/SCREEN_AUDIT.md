# Screen and interaction audit

[Screen index and issue numbers](REVIEW_MAP.md) · [Kotlin preview](README.md) · [Project board](https://github.com/users/StevenBuglione/projects/1) · [Accessibility](https://developer.apple.com/design/human-interface-guidelines/accessibility) · [Buttons](https://developer.apple.com/design/human-interface-guidelines/buttons) · [iPad layouts](https://developer.apple.com/design/human-interface-guidelines/designing-for-ipados)

## What this review covers

The comparison uses the [client routes](../screens/src/commonMain/kotlin/wordperch/ui/screens/WordPerchApp.kt), [settings categories](../screens/src/commonMain/kotlin/wordperch/ui/screens/settings/Settings.kt) and [admin destinations](../screens/src/commonMain/kotlin/wordperch/ui/screens/setup/Admin.kt) on main at `db864662`. The board snapshot contains 247 items, including 91 Done, 70 Backlog, 27 Ready, 7 In progress, 31 In review and 21 Blocked.

The [index](REVIEW_MAP.md) connects 136 of the 156 remaining items to at least one example. Some issues involve the service behind a view. A link means the interaction is relevant for review. It says nothing about implementation status. The other 20 items are grouped below. Historical issue links provide context for existing screens.

The original 147 examples covered the most visible paths but left large gaps behind Profile, at the end of a book and after a failed or interrupted action. The revised catalog has 207 named examples. A single example may include several steps. A role, filter, version, keyboard, error, translated string or permission combination can introduce additional states. Exhaustive state and physical-device sign-off remain open.

## Where to spend review time

| Area | Finding | Review the proposal | Before production |
|---|---|---|---|
| Home and navigation | Profile carried multiple signals and several different destinations. Scrolling a large shelf made it easy to lose the current selection. | Move focus between tabs, row and profile. Compare the four equal phone targets with top tabs on larger displays. Try Home before first read. Check that inspecting another cover preserves the last book and reading changes it. | Verify motion with a long real catalog, translated labels and D-pad focus returning to the original row. |
| Author | One long shelf buried older books and assumed a single series. | Compare Mae Linden’s 58 titles with a single-book author. Expand the biography. Search by series, browse volumes in order, and check Back restores both the selection and the original title. | Check incomplete series, co-authors, multiple editions, real author images and larger libraries on hardware. |
| Title details | A narrow centered stack left too little room for the synopsis and hid the series on TV. | Compare the frosted cover light with Home. Open the byline. Scroll below Chapters to meet the cast. Check inline progress and chapter previews. Compare the chapter grid with the phone list and open Discover. Switch between books, recordings and podcasts. | Verify long translated titles, missing metadata, real chapter lengths and remote focus on hardware. Check contrast on very light covers and titles with limited metadata. |
| Library | Missing secondary routes made it hard to evaluate a household with overlapping sources. | Compare Overview with Discover. Follow Library options → Genres & tags → title → Book options. Compare file types, unavailable loans, grouping and separating copies. Check the import and source review states. | Validate large table sorting, merge conflicts and unavailable files. Acquisition in #151 is only an optional suggestion to a librarian. |
| Reading and listening | A compact display needs controls that leave room for the text. A detour must never trigger playback. | Change mode in the bottom pill shared with X-Ray, Display and Chat. Compare the word position after a pace change, a chapter lookup and a conversation. Try marks, find in book, original pages, illustrated panels, timers, music, book finish and a reflection. | Real pagination, comic zoom, audio routing and synchronization, RSVP cadence, OS gestures, lock screen, watch and car require separate validation. |
| Chat | Conversation and brainstorming could feel like two modes. On the short landscape tablet, the picker could request a negative maximum offset. | Compare the phone chat list, sliding history and open reply. Check search, drag dismissal and draft restoration. Open Thinking, effort, accounts and context. Change sorting, unread state, message version, quoted answer, feedback or fork. Try an interrupted turn. | Keyboard tracking, queuing, full message trees, temporary expiry, multiple live chats and all provider branches still need implementation. |
| Interactive answers | The relationship diagram did not show how a reader could distinguish an inference from an event. Complex answers lacked a way to inspect changes over time. | Compare Family and Trust, choose a chapter, check the passage and return. Select a portrait or object. Try Trace this relationship in chat. In the business example, change a month and compare the effect of subscriber loss. | Only two bonds and three people are authored. Stress-test larger families, indirect links, unsupported claims, partial responses and different spoiler boundaries. |
| Recap and quiz | A secondary quiz button clipped on the narrow text side of a landscape recap. | Start a recap paused. Change its scope, advance, follow a reference and return. Try each practice format, then use chat or voice help during a question. | Check large text, speech recognition, optional feedback, new question plugins and saved review state. |
| Notebook | Earlier demos focused on writing. A user also needs to understand changes and undo them. | Try document blocks, agent suggestions, history, conflicting versions, unsynced drafts, saved study, quote sharing and scoped export. | Check real autosave, concurrent edits, lossless restore, content attribution and device-specific keyboards. |
| Settings | A short list omitted reading, appearance, privacy, account departure and other everyday preferences. | Start with the passage preview. Change one setting and rotate. Compare the 16 categories including accessibility. Only an owner can open Admin. | Validate screen readers, large text, real locale and right-to-left layouts. Sample preferences demonstrate a selection or preview, not system-wide persistence. |
| Account and setup | Sign-in alone did not cover ownership, expiration, relinking or the consequences of leaving. | Try a first connection, claim, second reader, failed access, expired approval, unresolved revocation and import conflicts. Review sign-out, change server and deletion separately. | No identity provider, key, file, email, QR, payment or export operations. Review the final provider authorization screens separately. |
| Administration | One page stood in for eleven destinations. A long server name competed with Back and Home on the phone. | Check the status summary, readers, sign-in, libraries, AI policy, Home curation, plugins, feedback, jobs, keys and server settings. Cancel a reader change with Back, then confirm and undo. | Real RBAC, last-owner protection, validation, job events, audit trails, restore and all error permutations are outside this mock. |
| TV and companion | Personal settings, history and admin material can expose details across a room. | Navigate by arrows and Enter. On a private step choose Use phone. The TV stays on the handoff while the phone shows the task. End the private session. | Two frames share synthetic state. Verify actual account isolation, lost pairing and focus recovery on hardware. |

## Layout review

- Portrait iPhone and Android phone frames measure 402 × 874 and 360 × 800. The landscape phone is 874 × 402 with side and bottom insets. A fixed Back control should stay outside the scrollable detail.
- iPad uses 834 × 1194 and 1194 × 834. Android tablet uses 800 × 1280 and 1280 × 800. The 1024 × 600 and 1366 × 1024 frames exercise short and large landscape layouts. Keep controls reachable after a change of orientation. Reflow choices when the available content width shrinks.
- Web uses 600 × 760 and 1440 × 900. The TV uses 1920 × 1080 with room around the focus indicator. Voice stays dark. The TV pairing examples require the TV frame. Some menus and personal content move to the phone.
- Review tap areas separately from visible icons. Check Back, arrows, touch, focus, appearance and reading order independently. A capture can detect overflow but cannot prove touch comfort or accessibility.

## Board work without a dedicated reader destination

| Work | Related items | Evidence still needed |
|---|---|---|
| Review and distribution | #1, #31, #32, #80, #81, #86 | Cross-device verification, release criteria and update rehearsal |
| Maintenance and architecture | #37, #40, #41, #97, #98, #171, #237 | Contracts, cleanup and scope decisions |
| Provider decisions | #59, #69 | Qualification and eligibility evidence |
| Hardware and test infrastructure | #115, #123, #221, #222, #245 | TV support, remote and simulator reliability, fixtures and deterministic tests |

## Sign-off boundary

The screenshots come from Kotlin Compose Desktop with synthetic material. Settings choices, server actions, device pairing and answer updates use local example state. Restarting an example discards that state. Voice does not record. The browser frame is a layout simulation. Use the [verification record](../../docs/v2.0/IMPLEMENTATION_STATUS.md) and [Intelligence qualification checks](../../docs/v2.0/intelligence/qualification.md) for shipping claims. The preview branch does not update the household installation.
