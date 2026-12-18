# Reader and UI handoff

This handoff records the Kotlin implementation. For the Flutter port, use the [Playground guide](../../apps/flutter/README.md) and [client checks](../contributing/flutter-client.md). The Kotlin sources linked below refer to the shipping baseline.

Read [the screen map](https://github.com/StevenBuglione/wordperch/blob/db864662113a2885e69f3836181da25b6b8e7a00/ui/screens/README.md) first. The shared Compose app owns the experience on web, Android, Android TV, iPhone and iPad. [Reader behavior and motion](premium-reader.md) describes the interactions in detail. Source for the library, playback and study controls lives in the same module.

## Preview a change

The [desktop Playground](https://github.com/StevenBuglione/wordperch/tree/db864662113a2885e69f3836181da25b6b8e7a00/ui/catalog) runs the real screens against [synthetic books](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/design/fixtures/sample.json). On the NixOS workstation, use `tools/dev/playground.sh`. On other development machines with the desktop toolchain installed, run the Gradle task directly.

```sh
./gradlew :ui:catalog:hotRunDesktop --mainClass wordperch.ui.catalog.PlaygroundKt --auto
```

Choose the device and screen in the sidebar. Save shared UI changes to reload. For a private catalog use the [Kavita Playground instructions](premium-reader.md#run-the-playground). Keep real covers, notes, reader sessions and recordings out of Git. Switch back to the fixture before making shareable captures.

## Sheets

Every sheet opens in the kit's [`WpModal`](https://github.com/StevenBuglione/wordperch/blob/db864662113a2885e69f3836181da25b6b8e7a00/ui/kit/src/commonMain/kotlin/wordperch/ui/kit/Modal.kt), usually with a [`WpSheet`](https://github.com/StevenBuglione/wordperch/blob/db864662113a2885e69f3836181da25b6b8e7a00/ui/kit/src/commonMain/kotlin/wordperch/ui/kit/Navigation.kt) inside. Don't draw a sheet's own scrim, insets or Back handling.

- **Dismissal.** Back, Escape, a scrim tap and a downward swipe each take one step. A page inside a sheet goes first: an X-Ray person, a Book menu page or an account under review. Then the sheet closes. Register those inner pages with `BackLayer`, or pass `back` to `WpSheet`.
- **Drafts and approvals.** Guard unsaved writing with `rememberDraftGuard` and `DraftPrompt`. Pass `hold` while an approval or request runs, so nothing closes the sheet.
- **Safe area.** On a phone the surface reaches the bottom and both landscape edges, while its controls stay clear of the home indicator and cutouts. Elsewhere the whole sheet sits inside the safe area. The keyboard pushes the sheet up.
- **Focus.** On TV, focus moves into the sheet as it opens. Remote or Tab focus never leaves it. When the sheet closes, focus returns to the control that opened it, unless the sheet closed by opening another screen. Controls built on `wpTap` take part on their own.
- **Navigation.** On a tablet and the web, the navigation bar is hidden while a sheet is open, so nothing stays tappable above the scrim. A phone keeps its tab bar, because hiding it would move the screen under the sheet.
- **Requests under way.** Back never cancels a save. A panel that is sending something, such as a spoken note on TV, holds Back and closes once the request finishes.

## Going back

Back always takes one step, in the order of `AppModel.back()`. First a sheet or a page inside it closes, then a menu or a panel, then a screen's own step (`backStep`), and then the screen itself. The back button, Escape, a remote's Back, Android's system Back and the back swipe all use that order.

- **Back swipe.** On an iPhone and iPad, a swipe from the leading edge goes back ([`BackSwipe`](https://github.com/StevenBuglione/wordperch/blob/db864662113a2885e69f3836181da25b6b8e7a00/ui/screens/src/commonMain/kotlin/wordperch/ui/screens/BackSwipe.kt)). The screen follows the finger, and the one beneath shows through with a slight parallax and shade. Letting go past 35% of the width goes back, and so does a quick flick. Anything shorter springs back. A drag that starts away from the edge, runs up or down, or uses two fingers stays with the screen.
- **Steps inside a screen.** When Back would close something in place, such as a phone's Settings section page, a Notes filter or a docked panel, the screen gives a little under the finger and Back takes that step on release. A screen that sets `backStep` also sets `backStepWants`, which says without acting whether the step would close something. With that, the swipe knows when it would leave the screen.
- **The reader.** In the reader, a horizontal swipe turns the page. So the back swipe never starts there, from any part of the page. Only the reader's back button goes back. A book being read is also never drawn beneath a swipe, because drawing it would start reading. Back then plays its usual move.
- **Sheets** close with a downward swipe, as described under Sheets. The back swipe doesn't start while one is open.
- **Android** keeps the system's predictive back gesture. It drives the same swipe state, so the screen follows the gesture, the screen beneath shows through, and letting go or cancelling ends it the system's way. Back from the first screen leaves the app.
- **Web.** The browser keeps its own back and forward buttons, its edge swipe and its history (#42). The app draws no swipe of its own there.
- **Reduce Motion.** Nothing moves under the finger. Going back is a crossfade.

## Review the flow

1. Start in the library. Select a cover and go back. Confirm that the image stays anchored, the shelf returns to its scroll position and keyboard or remote focus returns to the selected book.
2. Open a book. The reader waits for the user to start timed reading or speech. Check Page, Focus and Listen, the saved position, seeking, pause, interruption and direct exit to the app.
3. On a phone, open Display and Contents, scroll to the end, change a setting and swipe the sheet down. Long-press a word, choose Translate and rotate both ways. The sheet should cover the home indicator and both landscape edges. Its buttons should stay above the indicator and inside the cutout margins. Release a short drag and check for a gap, then swipe down to return to the same passage. Test the keyboard, large type and reduced motion.
4. On a tablet and web, resize with the book, navigation and notes open. Check back, escape, keyboard traversal and deep links. Verify the production Wasm build separately.
5. On TV, use the directional remote for pairing, book selection, playback, sheets and back. Every action needs a visible focus target. Check that the active reader and private material remain separate across accounts.
6. Save a highlight, edit the note, leave and return to the source. Check study with sources only. Use synthetic material for [provider trials](../v2.0/intelligence/implementation.md).

## Verify and hand off

```sh
./gradlew :ui:kit:desktopTest :ui:screens:desktopTest :ui:catalog:render
./gradlew :apps:web-kmp:verifyWebDistribution
```

For a smaller run across phone portrait, phone landscape, tablet, TV and web, use the scene keys in [Render.kt](https://github.com/StevenBuglione/wordperch/blob/db864662113a2885e69f3836181da25b6b8e7a00/ui/catalog/src/desktopMain/kotlin/wordperch/ui/catalog/Render.kt). The following command uses the sample library. Its images and text records go to `ui/catalog/build/catalog/`.

```sh
WP_LIVE=1 WP_PARITY_ONLY=home,book,notebook,focus,listen,listen-sleep,page-display,page-contents,word-define,word-translate,xray-entry,passage-note,book-report,account-leave-detail,book-more,note-save,settings,settings-pick,note-conflict-under,swipe-book,swipe-reader,swipe-settings,quiz,sign-in ./gradlew :ui:catalog:render
```

Inspect the affected screens and transitions. Record device, build, input, transport and any untested states in the handoff. Follow the [platform instructions](../contributing/README.md#choose-a-client) for device verification. [Earlier design work](https://github.com/StevenBuglione/wordperch/tree/f86a1a24c88119d4d1da02a0d471597c9531cca4/docs/tv-redesign) is available in Git history.
