# WordPerch mobile design review

The active design sequence for [#288](https://github.com/StevenBuglione/wordperch/issues/288) applies to the shared Flutter reader and Studio. Start with the 402 × 874 portrait phone. Keep the original Navigation and Study kit for composition, Apple Music for material and transport, Apple Books for page interactions and Apple TV for browsing and return. Use these references privately. Compare each candidate to the same content and gesture on the preceding build.

## Order of work

| Phase | Outcome | Exercise before approval |
| --- | --- | --- |
| 1. Continuous surfaces | One background through scrolling, safe areas, keyboard changes and route entry. Controls float above it. | Check both edges in Home, Library, Search, Details, Ask, Notebook and fixed pages. Use light, dark, saturated and absent jackets. Verify overscroll, reverse direction and the last actionable item. |
| 2. Material and movement | Adapt to the content beneath controls. Keep the same hierarchy in solid, high contrast and reduced motion. Harmonize type, glyphs, hit targets and corners. | Hold the selection across tabs, reverse and cancel. Play, minimize, scroll, expand, interrupt and return with one player. Check compact and full controls against the original clips. |
| 3. Discovery | Center the last book, separate continue and recent shelves, preserve navigation state through a large catalogue. | Search, filter, open an author, series and two volumes, then return to the original result and offset. |
| 4. Reading | One reachable mode control for Page, Focus and Listen. Keep explicit Play and the intentional full black playing Focus canvas. | Read, zoom fixed pages, change speed, select chapters and text, open X-Ray, cancel a pull, minimize, resume and close with reading position intact. |
| 5. Conversation | One anchored composer in Ask, a passage and a note. Keep the model name and chevron unboxed. Make context and the spoiler boundary clear. | Start empty. Compose multiple lines, change scope, remove a source, switch model, send, stop, check a citation and return. Distinguish dictation from simulated Talk. Verify unavailable and source-only states. Preserve drafts. |
| 6. Writing | A searchable Notebook and one continuous document using AppFlowy and the accessible text path. | Start with a blank body. Write, select across paragraphs, revise, undo, inspect the source, save, reopen and find the same note. Verify conflicts. Prove persistence before offering rich documents outside Studio. Keep proposed voice edits reviewable and reversible. |
| 7. Accounts and recovery | Apply the established hierarchy to sign-in, settings, owner administration and degraded states. | Exercise errors, recovery, empty states and a role change. Verify accessible labels, focus and availability of each action. |
| 8. Interactive answers | After approval of the foundation, reuse the approved text, citation, action and revision patterns for OpenUI and GenUI. | Review the recap story, a tap-only quiz with a return from Explain, X-Ray relationships and suggested edits in notes. Include text alternatives, spoiler boundaries and source verification. |

## Reader checks for phases 1 and 2

On the 402 × 874 phone, start with **Focus → Resume across reading modes**. Stop the tour and try these actions by hand as well.

- Open Focus from Page and change the pace without starting playback. The jacket color must extend above Back and More and below the controls. Check the chapter, title, centered word and speed at both ends of the slider. During playback only the centered word or phrase and chapter progress should remain. Tap to pause.
- Close the book. The strip above the tabs shows the jacket, title and current mode. Page shows chapter and progress when available. Focus gives the pace. Swipe up or tap to return to the saved place. Cancel a short drag, then swipe down to hide the strip. Dismissal leaves the saved place intact.
- Browse another title. Its Details page gives the first chapter room and offers its own reading action. Active narration takes precedence over a saved place. Scroll to fold the controls and use Navigation to unfold them. A paused book never starts speaking on return.
- In Listen, switch modes from the center control. Try the sleep timer, speed and chapter list, cancel a pull and minimize over Home. Confirm there is only one set of playback controls. Check the same flows with solid material, reduced motion and large text. Use the screen reader labels to distinguish sentence jumps from changing chapters.
- Compare the regular and expanded Ask composer with a draft from a passage. Keep the model, quote and draft intact on return. Private reference images stay in the offline comparison.

## Review checkpoints

1. Review phases 1 and 2 together before continuing. Keep the display fixed. Inspect slow gestures and ordinary speed, including partial, reversed, cancelled and settled states. Compare against the captured recordings as well as the kit. An earlier Studio view alone cannot approve a design.
2. Repeat with Play off. A saved answer does not exercise composing. Opening a note does not exercise writing. Keep generated feature work on hold until the plain reader, composer, editor, recovery and accessibility interactions have been reviewed.
3. Separate functional results, visual judgment, owner acceptance and device evidence. Record revision, renderer, input, display and transport. Real Safari, Home Screen, VoiceOver, hardware keyboard, real frame pacing and assistive technologies need their own checks. Keep private evidence, addresses, accounts and real covers out of Git.
4. Freeze a baseline only after owner review. Work on 360 × 800 next, then 874 × 402. Continue the remaining Studio presets individually. Retain all milestones #289 through #294. Existing server contracts, reader permissions, release qualification and installation boundaries remain in force.

Follow [the design plan](flutter-design.md) and [verification record](studio-review.md). Related interaction work includes #211, #242, #248, #55, #217, #247 and #64. Use Flutter for this sequence even where an older issue mentions a retired client.
