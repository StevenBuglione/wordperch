# WordPerch Studio

[Objective #282](https://github.com/StevenBuglione/wordperch/issues/282) tracks delivery. The design under review must be the screen a reader receives. Review data is disposable. A screenshot, mock response or TV-sized viewport alone cannot qualify a feature.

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
| Ask, Chat, Debrief | ask, ask_controller, chat, book_ask, voice, study, debrief | Empty, passage, context, model, streaming, cancel, unavailable, citation, quiz, recap, drafts |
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
