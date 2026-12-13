# Compose screens

[WordPerchApp](src/commonMain/kotlin/wordperch/ui/screens/WordPerchApp.kt) renders the active [AppModel route](src/commonMain/kotlin/wordperch/ui/screens/AppModel.kt). Each feature below shares the same navigation, device services and client. Start here for a cross-device change.

| Package | Responsibilities |
| --- | --- |
| [screens](src/commonMain/kotlin/wordperch/ui/screens) | App state, navigation chrome, shared loading and failure states, offline files, speech, alerts and queue storage |
| [setup](src/commonMain/kotlin/wordperch/ui/screens/setup) | Connect, claim, sign in, welcome and server administration |
| [library](src/commonMain/kotlin/wordperch/ui/screens/library) | Home, shelf, catalog, search, book details, cover transitions and inbox |
| [reader](src/commonMain/kotlin/wordperch/ui/screens/reader) | Page, Focus and Listen, text layout, display drawers, controls, gestures and reading progress |
| [notebook](src/commonMain/kotlin/wordperch/ui/screens/notebook) | Highlights, note editing, revisions, conflicts, offline writes and sharing |
| [study](src/commonMain/kotlin/wordperch/ui/screens/study) | Ask, explanations, recap, quizzes, practice and structured OpenUI views |
| [settings](src/commonMain/kotlin/wordperch/ui/screens/settings) | Preferences, accounts, plugins and Intelligence configuration |
| [tv](src/commonMain/kotlin/wordperch/ui/screens/tv) | Paired display reader, directional navigation, remote control, search and TV notes |

Put reusable visual controls in [kit](../kit). Keep network behavior in [shared/client](../../shared/client) and shared reading rules in [shared/core](../../shared/core). Platform integration belongs in [Wasm](src/wasmJsMain), [iOS](src/iosMain) or the [Android host](../../apps/android). The [desktop Playground](../catalog) exercises these same screens.

Run `./gradlew :ui:screens:desktopTest` for the [common tests](src/commonTest) and follow the [interaction checklist](../../docs/tv-redesign/ux-lockdown-handoff.md) before handing off a visual change.
