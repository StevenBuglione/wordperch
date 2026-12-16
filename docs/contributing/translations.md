# Translating the interface

WordPerch's interface text lives in XML catalogs that the web, Android, iPhone, iPad and TV apps share (#139). English is the source language. Every other language sits beside it and falls back to English for any string it lacks. Readers' books, notes, highlights and AI answers are never translated.

| Language | Folder | State |
| --- | --- | --- |
| English | `values` | Source |
| Spanish | `values-es` | **Machine-drafted. Needs review by a native speaker.** |
| Pseudo-locale | `values-en-rXA` | Generated, for testing. Every letter is accented, the text is about 30% longer and it's wrapped in ⟦ ⟧ so clipping at either end shows. |

The catalogs are in `shared/i18n/screens` and, for the kit's few words, `shared/i18n/kit`. Each area of the app has its own file, such as `strings_settings.xml` or `strings_reader.xml`. Every language uses the same file names and keys.

Run `python3 tools/i18n/flutter_catalog.py` after editing the catalogs. Commit the generated Dart messages with the XML. The Compose comparison builds read these same XML files directly.

## Which language a reader sees

The interface follows the device's language. A reader can choose another in **Settings → Personalize → Language**. Their server keeps the choice as the `ui.language` preference, so it follows them to each device, including a paired TV. Development builds also offer the pseudo-locale there.

`ProvideLanguage` (`ui/screens/.../i18n/Language.kt`) points each platform's own locale at the choice: the JVM default locale on the desktop, the configuration on Android, `AppleLanguages` on iOS and `navigator.languages` in the browser. Compose resources read it there. Right-to-left languages turn the layout around through `LocalLayoutDirection`.

## Writing interface text

Never put interface text in Kotlin. Add it to the area's English catalog and use it through the generated `Res` class:

```kotlin
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.reader_pages_left

WpText(pluralStringResource(Res.plurals.reader_pages_left, pages, pages), 13f, c.text3)
```

- **Use the WordPerch functions.** `stringResource`, `pluralStringResource` and `stringArrayResource` from `wordperch.ui.screens.i18n` read the strings `ProvideLanguage` already loaded. Compose resources' own functions of the same names block the UI thread on a string they haven't read yet, which stalls a frame on a device and can deadlock the Playground.
- **Placeholders** are positional: `%1$s` for text and `%1$d` for whole numbers. Never `%s`, never build a sentence by joining translated pieces. A language may need its words in another order.
- **Counts** use `<plurals>` with at least an `other` quantity, never `if (n == 1)`. Spanish, like English, has `one` and `other`; other languages have more.
- **Numbers and dates** go through `i18n/Formats.kt`: `number(n)`, `decimal(x)`, `monthShort(m)`, `dayMonth(m, d)`, `dayMonthYear(y, m, d)` and `ago(seconds)`. They follow the reader's language.
- **Outside composition**, such as an error message set in a catch block, an alert's text or a value a plain function returns, call `tr(Res.string.x, args)` from `i18n/Language.kt`. It reads every string, loaded for the language shown before the app draws. For a count outside composition, use the suspend `plural(Res.plurals.x, n, n)`.
- **Keys** start with the area's prefix, such as `reader_` or `admin_`, and name what the text is for, not its words: `admin_password_sign_in_note`, not `admin_readers_may_use_their_kavita_password`.
- **Names stay as they are**: WordPerch, Kavita, X-Ray, the names of AI providers and file formats.
- **Values the code matches**, such as a route, a preference value or a server's error code, stay in Kotlin. Only what a reader sees is text.

Mark a literal that is genuinely not interface text with an `// i18n-ignore` comment on its line, with a reason.

## Checks

```bash
tools/i18n/catalog check
```

`:ui:screens:desktopTest` runs this check first. It fails when:

- a language lacks an English string;
- a translation changes the placeholders, or a plural lacks `other`;
- the pseudo-locale is out of date (regenerate it with `tools/i18n/catalog pseudo`);
- a Kotlin file holds more hard-coded interface text than `tools/i18n/literals-baseline.json` allows.

The baseline only ever goes down. `tools/i18n/catalog literals <file>` lists what is left in a file, and `tools/i18n/catalog baseline` records lower counts.

## Seeing it

The Playground renders every scene in another language with `WP_LOCALE`. Each frame also writes the text that didn't fit to `<frame>.overflow.json`.

```bash
WP_LOCALE=en-XA tools/dev/gradlew :ui:catalog:renderParallel
tools/i18n/catalog overflow ui/catalog/build/catalog ui/catalog/build/catalog-en-XA
```

Each scene has five minutes (`WP_SCENE_TIMEOUT`, in seconds). A scene that throws or runs over stops its render shard at once and names itself, rather than holding the machine. Keep a language review to the scenes you changed with `WP_PARITY_ONLY`.

The second command lists the text cut short in the pseudo-locale that fits in English: a label to give more room or to shorten. Render `WP_LOCALE=es` to review Spanish in context. A scene still finds its buttons by their English labels, looked up in the catalogs.

## Adding a language

1. Copy each `values/strings_*.xml` to `values-<language>/` (for example `values-fr`, or `values-pt-rBR` for a regional variant). Translate every string, keeping the keys and placeholders.
2. Add the language to `LANGUAGES` in `tools/i18n/catalog`, to `uiLanguages` in `i18n/Language.kt` (named in itself) and to `ReaderAccountStore.LANGUAGES` on the server.
3. If its plural rule isn't English's ("one" for exactly 1, "other" otherwise), add the rule to `Words.plural` in `i18n/Language.kt`.
4. If it's written right to left, check that its language code is in `rightToLeft` in `i18n/Language.kt`.
5. Run `tools/i18n/catalog check`, then render the Playground in it and read every frame.
6. Record in the table above who reviewed it.

`tools/i18n/catalog missing <language>` lists the English strings a language doesn't have yet. Missing strings show in English until they're translated.

## Spanish glossary

The Spanish draft uses neutral Spanish, addresses the reader as *tú* and uses sentence case. Keep these terms consistent:

| English | Spanish |
| --- | --- |
| book | libro |
| library | biblioteca |
| reader (a person) | lector |
| owner (of the server) | propietario |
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
| invitation code | código de invitación |
| device | dispositivo |
| TV | TV |
| pair, unpair (a TV) | vincular, desvincular |
| download, upload | descargar, subir |
| Ask | Preguntar |
| X-Ray | X-Ray |
| Recap | Resumen |
| Quiz | Cuestionario |
| Study | Estudio |
| Listen | Escuchar |
| Inbox | Bandeja de entrada |
| Intelligence | Inteligencia |
| AI | IA |
| model (AI) | modelo |
| chapter | capítulo |
| page | página |
| reading position | posición de lectura |
| spoiler | spoiler |
| permission | permiso |
| plugin | complemento |
