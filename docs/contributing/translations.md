# Translating the interface

WordPerch's interface text lives in XML catalogs that the web, Android, iPhone, iPad and TV apps share (#139). English is the source language. Every other language sits beside it and falls back to English for any string it lacks. Readers' books, notes, highlights and AI answers are never translated.

| Language | Folder | State |
| --- | --- | --- |
| English | `values` | Source |
| Spanish | `values-es` | **Machine-drafted. Needs review by a native speaker.** |
| Pseudo-locale | `values-en-rXA` | Generated, for testing. Every letter is accented, the text is about 30% longer and it's wrapped in ⟦ ⟧ so clipping at either end shows. |

The catalogs are in [apps/flutter/i18n/screens](../../apps/flutter/i18n/screens) and, for the kit's few words, [apps/flutter/i18n/kit](../../apps/flutter/i18n/kit). Each area of the app has its own file, such as `strings_settings.xml` or `strings_reader.xml`. Every language uses the same file names and keys.

Run `python3 tools/i18n/flutter_catalog.py` after editing the catalogs. Commit the generated Dart messages with the XML.

`strings_hosts.xml` holds the few words people see without the app: the page that starts it in a browser, an alert without words of its own, and the camera question, Shortcuts and Siri on an iPhone. `flutter_catalog.py` writes them into `web_reader/index.html`, `web_reader/sw.js` and `ios/Runner/*.lproj`, so don't edit them there. Android's notices get their words from the app.

Add a text together with the screen that shows it. `python3 tools/i18n/unused_texts.py`, part of the gate, names every text whose name stands nowhere in `apps/flutter/lib`. With `--remove` it takes them out of every language, and `tools/i18n/catalog pseudo` and `flutter_catalog.py` then bring the rest up to date. A text chosen while the app runs is safe as long as the code chooses between getters, such as `words.closeBook`, and never builds a name.

`dart run tool/spoken.dart`, part of the gate, finds English text in the app's code that belongs in the catalogs. `tool/spoken.allow.json` lists what may stay: product names, typefaces, units and text no reader sees, each with its exact words and a reason. Its `left` numbers count the texts in each file that haven't moved yet, and they only go down. Lower a file's number when you move its words. Run it with `--list` to see them. It looks for several words together, a word beside a value and single capitalized words, so a lone lowercase word can slip past. In code without a `BuildContext`, `shownWords` holds the catalog of the language the app shows.

## What the server writes

Notifications, the inbox, the Problems page and what WordPerch says about a plugin come from the server. The app sends its language with each request, in `Accept-Language`, and the server makes the sentence when it's read. An app that sends none gets English.

- **In a handler:** `support::language(&parts)` gives the [`Language`](../../crates/core/src/language.rs) of the request. Pass it to whatever builds the answer.
- **The words:** both languages stand side by side where the sentence belongs, as `language.pick("English", "Español")` or, with values in it, as `match language { … }`. The server has no catalog files.
- **Words that travel before the language is known**, such as an AI provider's terms, are a [`Told`](../../crates/core/src/told.rs): both languages, picked when the answer is written. A company's own words go in as they are and stay the same in both.
- **What is kept:** store what happened, never a finished sentence. [Notifications](../../crates/library-api/src/inbox/told.rs) keep their facts as JSON beside the English text. Rows from before that show as they were stored.
- **Notifications to a phone** use the language its app was last in, kept in `push_device.language`.
- **Said by the app:** a refusal or a study or word message with a code, in [`problem_words.dart`](../../apps/flutter/lib/reader/intelligence/problem_words.dart), and the steps of an AI answer, whose English lines stay fixed, in [`thinking/words.dart`](../../apps/flutter/lib/reader/thinking/words.dart). A new code or line needs its words there.
- **Fixed lines from a book's page:** the questions under an explained passage and where a passage stands ("Chapter 4", "From the book"), in [`study/book_lines.dart`](../../apps/flutter/lib/reader/study/book_lines.dart).
- **Titles saved in a note**, such as "Recap of chapters 2–5", are written once, in the language of the request that saved them. Notes saved earlier keep their words.
- **Not translated:** what a plugin's author or an AI company wrote, and passages from a book.

`python3 tools/i18n/server_texts.py`, part of the gate, counts the sentences that still stand only in English. `server_texts.json` gives each file its number, which only goes down, or a reason why its sentences aren't counted, such as instructions for an AI. Use `--list` to see them and `--lower` after translating some. The count is an upper bound: it includes sentences nobody has sorted yet, and refusals that the app already words by their code.

## Numbers, prices and dates

Spanish writes `1.234,5` where English writes `1,234.5`. Write the number the English way and pass it through `words.figures(…)` before it goes into a sentence. That is the only place that turns the marks around ([`figures.dart`](../../apps/flutter/lib/domain/figures.dart)), and it works on prices and sizes too, such as `$0.15` or `2.4 MB`. A widget in `lib/ui`, which has no catalog, calls `figuresIn` with the locale's language.

Spanish puts a space before the percent sign, so write a share as `words.readerPercent(24)`, which gives `24 %` or `24%`.

Take dates and times from `MaterialLocalizations`, which follows the app's language. `dayAndTime` in [`moments.dart`](../../apps/flutter/lib/reader/i18n/moments.dart) gives both together.

## Which language a reader sees

The interface follows the device's language. A reader can choose another in **Settings → Personalize → Language**, or **Settings → Theme & text → Language** on a phone. The page says that the Spanish is an unreviewed draft. Take that sentence out of `language_note`, and out of the README, once a native speaker has reviewed it. Their server keeps the choice as the `ui.language` preference, so it follows them to each device, including a paired TV. Development builds also offer the pseudo-locale there.

The Flutter [locale delegate](../../apps/flutter/lib/reader/i18n/language.dart) resolves the preference. Use the generated getters and methods through `context.words`. For example, [the timeline](../../apps/flutter/lib/reader/page_timeline.dart) uses `words.readerChapterBriefMinutesLeft(percent, left.chapter)`. This keeps display strings separate from server values, preference keys and route identifiers.

## Writing and checking copy

1. Choose a stable key in the English XML file for the feature, such as `reader_chapter_line`. Include the whole sentence. Use `%1$s` for text and `%1$d` for integers. Use `<plurals>` for counts and include an `other` quantity. Keep WordPerch, Kavita, X-Ray, provider names and file formats intact.
2. Translate each key and retain the positional placeholders. Run `tools/i18n/catalog missing es` to find untranslated strings.
3. Regenerate the pseudo-locale and Dart messages. Commit the XML and generated Dart together.
4. In a debug reader, switch to Spanish and the pseudo-locale. Check text wrapping, focus and screen reader labels on narrow screens and TV. The comparison Playground uses fixed examples.

```sh
tools/i18n/catalog pseudo
python3 tools/i18n/flutter_catalog.py
tools/i18n/catalog check
python3 tools/i18n/flutter_catalog.py --check
(cd apps/flutter && flutter test test/front_words_test.dart)
```

`tools/dev/flutter-review check` runs both checks first, so a missing translation stops it before any test starts.

## Adding a language

Copy the English catalogs into the corresponding locale folders. Update `LANGUAGES` in both catalog tools, the generated message lookup and plural rules, `readerLocales` in the locale delegate and the [language picker](../../apps/flutter/lib/reader/i18n/language_picker.dart). Check fallback, directionality and plurals in the reader and record who reviewed the translation.

## Spanish glossary

The Spanish draft uses neutral Spanish, addresses the reader as *tú* and uses sentence case. Keep these terms consistent:

| English | Spanish |
| --- | --- |
| book | libro |
| library | biblioteca |
| reader (a person) | lector |
| owner, admin (of the server) | administrador |
| server | servidor |
| Home | Inicio |
| Library (tab) | Biblioteca |
| Series | Series |
| Authors | Autores |
| Notes, note | Notas, nota |
| highlight | resaltado |
| bookmark | marcador |
| shelf | estante |
| Search | Buscar |
| Settings | Ajustes |
| Admin | Administración |
| sign in, sign out | iniciar sesión, cerrar sesión |
| account | cuenta |
| password | contraseña |
| password (of the app lock) | código |
| invitation code | código de invitación |
| device | dispositivo |
| TV (the device) | televisor |
| computer | ordenador |
| TV (in a product's name, such as Android TV) | TV |
| pair, unpair (a TV) | vincular, desvincular |
| download, upload | descargar, subir |
| Ask | Preguntar |
| X-Ray | X-Ray |
| Recap | Resumen |
| Quiz | Cuestionario |
| Study | Estudio |
| Listen | Escuchar |
| Inbox, What’s new (on the TV) | Bandeja de entrada |
| alert, notification | notificación |
| Intelligence | Inteligencia |
| AI | IA |
| model (AI) | modelo |
| chapter | capítulo |
| page | página |
| reading position | posición de lectura |
| spoiler | spoiler |
| permission | permiso |
| plugin | complemento |

Say one action one way:

| English | Spanish |
| --- | --- |
| Resume (something already opened) | Reanudar |
| Continue (the next step) | Continuar |
| Continue reading, Continue watching | Seguir leyendo, Seguir viendo |
| Try again (a button) | Reintentar |
| Try again (in a sentence) | Inténtalo de nuevo |
| Check again, Ask again | Volver a comprobar, Volver a preguntar |
| Show answer, Reveal answer | Mostrar respuesta |
| Read passage | Leer pasaje |
| Search, Find, Look for (in a search field) | Buscar … |
| Keep (a helper) | Conservar |
| Remove (a helper) | Eliminar |
| flashcard | tarjeta |

Put a passage or a title in « », with `words.quoted(passage)` in Dart. After a comma or a colon, start with a small letter: `words.midway(date)`.
