# Compose screens

[WordPerchApp](src/commonMain/kotlin/wordperch/ui/screens/WordPerchApp.kt) renders the active [AppModel route](src/commonMain/kotlin/wordperch/ui/screens/AppModel.kt). Each feature below shares the same navigation, device services and client. Start here for a cross-device change.

| Package | Responsibilities |
| --- | --- |
| [screens](src/commonMain/kotlin/wordperch/ui/screens) | App state, navigation chrome, shared loading and failure states, offline files, speech, alerts and queue storage |
| [setup](src/commonMain/kotlin/wordperch/ui/screens/setup) | Connect, claim, sign in, welcome and server administration |
| [library](src/commonMain/kotlin/wordperch/ui/screens/library) | Home, shelf, catalog, search, book details, cover transitions and inbox |
| [reader](src/commonMain/kotlin/wordperch/ui/screens/reader) | Page, Focus and Listen, text layout, display drawers, controls, gestures and reading progress |
| [notebook](src/commonMain/kotlin/wordperch/ui/screens/notebook) | Highlights, note editing, revisions, conflicts, offline writes and sharing |
| [ai](src/commonMain/kotlin/wordperch/ui/screens/ai) | Chats and the conversation every AI feature opens: the composer with its model chip, the model sheet, the chat beside the page; the AI activity indicator and Activity, with Stop (#211) |
| [study](src/commonMain/kotlin/wordperch/ui/screens/study) | Ask, explanations, recap, quizzes, practice and structured OpenUI views |
| [settings](src/commonMain/kotlin/wordperch/ui/screens/settings) | Preferences, accounts, plugins and Intelligence configuration |
| [tv](src/commonMain/kotlin/wordperch/ui/screens/tv) | Paired display reader, directional navigation, remote control, search and TV notes |

## Tabs and Back

Each tab (Home, Library, Series, Authors, Notes, Search, Settings, Inbox) keeps its own screen stack in [AppModel](src/commonMain/kotlin/wordperch/ui/screens/AppModel.kt). `AppModel.tab(id)` switches tabs, and switching back returns to the screen the reader left, including an open book. Each screen keeps its saved state, such as its scroll position, for as long as it stays in its tab. The Library shelf also keeps its scroll when it reloads. Tapping the tab that's already showing goes back to that tab's root screen. On the root screen, tapping it again scrolls the page and its horizontal shelves back to the start. Screen readers hear "Library" or "Library, top".

Back, Escape and the browser's Back button step back within the tab. From another tab's root screen, Back goes to Home, to the screen the reader left there. It never crosses into a third tab. On a phone, Series and Authors open as pages under Library. Signing in, signing out or opening a link starts every tab afresh. A detour into another tab's screen, such as Settings opened from an explanation in Notes, isn't kept when the reader switches tabs.

Put reusable visual controls in [kit](../kit). Keep network behavior in [shared/client](../../shared/client) and shared reading rules in [shared/core](../../shared/core). Platform integration belongs in [Wasm](src/wasmJsMain), [iOS](src/iosMain) or the [Android host](../../apps/android). The [desktop Playground](../catalog) exercises these same screens.

Run `./gradlew :ui:screens:desktopTest` for the [common tests](src/commonTest) and follow the [interaction checklist](../../docs/tv-redesign/ux-lockdown-handoff.md) before handing off a visual change.
