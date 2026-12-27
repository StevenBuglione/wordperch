# What plugins and helpers can do next

**Decision record for [#417](https://github.com/StevenBuglione/wordperch/issues/417), under [#416](https://github.com/StevenBuglione/wordperch/issues/416). December 26, 2026. Designed. Nothing here is built.**

Today a plugin can look up facts, bring a library, voice, music or an AI, and add small pages. It can't see the library, act on a
book, read a file or send one. This record gives it those, and gives [helpers](creations.md) the same functions under the same
permissions. The draft contract is [`drafts/plugin-next.wit`](drafts/plugin-next.wit). No build uses it. A parser has read it, and no
plugin has been built against it.

## Decision

| Question | Answer |
|---|---|
| Who uses these functions? | Helpers, plugins and container programs. One set, one list of permissions, one place in the server that checks. |
| How does the contract grow? | Each part is a **new, optional interface**. No record or enum that exists today gets a new field or case. |
| Who gives permission? | The admin for the plugin, and each reader for what is personal. |
| What limits what comes back? | The reader it runs for: books they can open, and text up to the furthest place they have read. |
| How is a change made? | As a set: gathered, shown, made, and undone as one. |
| How does long work run? | In short repeated steps that survive a restart. |

### Why only new interfaces

Tried on December 26, 2026 with a plugin built for API 2.0 (`plugins/fixtures/minimal`):

| Change to the contract | The old plugin |
|---|---|
| None | Loads |
| A new interface | Loads |
| One more field in `contributions` | Refused: "expected record of 7 fields, found 6 fields" |
| One more case in `view-slot` | Refused: "expected enum of 5 names, found 4 names" |

So what a plugin offers (actions, pages, fields, destinations) is said in its **manifest**, and the server calls the matching interface.
The manifest also lets the server show an action's name without starting the plugin.

### The same functions, and where they differ

| | Helper | Plugin | Container program |
|---|---|---|---|
| Reaches the functions | Through its blocks | Calls them | Through its plugin's component only. The program gets input and gives output. |
| Permissions | Worked out from its parts | Asked for in its manifest | Its plugin's |
| Runs for | The reader who made it | Whoever used it, or nobody for a schedule | The same as its plugin |
| Asks an AI | One question a rule, checked | `assistant.ask`, checked the same way | Its plugin asks |
| Book files, making books, sending files | No | Yes | Its plugin does |

The last row differs because those need code. A program gets no functions of its own, because whatever leaves a container is
harder to hold to one reader.

## Permissions

What a person reads, word for word. The admin sees all of them. **Each reader is asked too** where the last column says so, and
until they agree the plugin gets nothing of theirs.

| Permission | English | Spanish (draft) | Asks each reader |
|---|---|---|---|
| `books:read` | See the books you can open | Ver los libros que puedes abrir | No |
| `reading:read` | See what you read and how far you are | Ver qué lees y por dónde vas | Yes |
| `notes:read` | See your highlights and notes | Ver tus resaltados y notas | Yes |
| `notes:write` | Add notes to your notebook. You can undo it | Añadir notas a tu cuaderno. Puedes deshacerlo | Yes |
| `passages:read` | Read the parts of a book you have read | Leer las partes de un libro que ya has leído | Yes |
| `fields` | Add its own details to books | Añadir sus propios datos a los libros | No |
| `books:change` | Change how books are listed. You can undo it | Cambiar cómo aparecen los libros. Puedes deshacerlo | No, but the person must be allowed to edit details |
| `collections:change` | Change your collections. You can undo it | Cambiar tus colecciones. Puedes deshacerlo | Yes |
| `files:read` | Read whole book files | Leer archivos de libros completos | No: the admin's alone |
| `files:make` | Make new books and copies. Your files stay as they are | Crear libros y copias. Tus archivos no cambian | No |
| `folders:write` | Save files in a folder you choose | Guardar archivos en una carpeta que elijas | No |
| `message` | Send you a message, once a day at most unless you allow more | Enviarte un mensaje, como mucho uno al día salvo que permitas más | Yes |
| `send` | Send what you write to a place you choose | Enviar lo que escribes a un sitio que elijas | Yes |
| `ai:ask` | Use your AI account, within the limit you set | Usar tu cuenta de IA, dentro del límite que pongas | Yes |
| `reader-schedules` | Do things for you at set times | Hacer cosas por ti a horas fijas | Yes |

- `library:read`, `text:read`, `network:`, `storage` and the others keep their meaning.
- **Together with the network, the words change.** A plugin with `notes:read` and `network:api.example.org` says: "It could send your
  highlights and notes to api.example.org." The server writes that line; the plugin can't.
- **A permission never gives a person more than they have.** The check is the caller's own Cedar permission *and* the plugin's.
  Someone who may not edit details can't do it through an action.
- **An update that asks for more** waits for a yes, as today.

## The library

[#418](https://github.com/StevenBuglione/wordperch/issues/418). Interfaces `books`, `own-fields`, `reading`, `marks`, `passages`, `changing`, `book-changes`.

- **Finding.** Words, up to eight tests, a shelf and an order. At most 200 books an answer, with a cursor. Tests on reading state
  need `reading:read`, or a plugin could learn who finished what by filtering.
- **Nothing about the rest.** A book the caller can't open answers like one that doesn't exist, and `total` doesn't count it.
- **The place is the limit**, applied by the host where the text is read. `passages.read` stops at the confirmed reach. People and
  places count only what was read. The server has a list of people today and none of places.
- **Its own fields.** Up to 20, declared with names in each language: a number, choice, day, yes or no, or tags. They are the same for everyone, or
  kept apart for each reader. People sort and filter by them. When the plugin is removed the admin chooses whether they stay.
- **Changing.** Details, covers, series, collections, joined copies. They go where the server's own found details go, so **what a
  person set by hand always wins** and the outcome says `kept-yours`.
- **A change set** keeps before and after under the plugin's or helper's name. Undoing puts back only what nobody changed since.
- **Hearing about changes.** One row for each book however often it changed, for 90 days. After that the plugin reads the library
  again. Nothing asks over and over: a plugin with `changes` in its manifest is called when there is something.
- **20,000 books.** One change set, one run and one query must hold that many. How fast isn't measured. The first piece of
  work measures it before anything else is built on it.

## Book files

[#419](https://github.com/StevenBuglione/wordperch/issues/419). Interfaces `book-files`, `book-making`, `file-kinds`, `file-reading`.

- **The original is never written to.** There is no function for it. A corrected book is a new copy, shown as another version.
- **The host opens archives**, with its own limits on parts, sizes and nesting, so a hostile file meets the code that already guards
  uploads. A plugin gets one part at a time, 64 KiB at once.
- **The host packs and checks** what a plugin makes, as it checks an upload.
- **New kinds of file.** The manifest lists endings and types. The plugin is given one file and an empty readable book, and can reach
  nothing else.
- **Places and notes** follow [the rule for another edition](library-identity.md): they move when their words are found exactly. The rest stay with
  the old copy, and the reader sees how
  many before choosing.
- **Protected books** answer `not-allowed`, and WordPerch lists no plugin that removes protection.

| Limit | Value |
|---|---|
| A file read or made | 512 MiB |
| Parts in a book | 10,000 |
| A step | 5 seconds, and the plugin's usual memory |
| Turning one file into a book | 10 minutes |

## Actions and long jobs

[#420](https://github.com/StevenBuglione/wordperch/issues/420). Interfaces `actions`, `jobs`, `reader-schedules`.

- **Where:** a book, several books, a series, an author, a passage, a finished chapter. The manifest gives the name, one of WordPerch's
  icons, a form if it needs one, and who may use it.
- **Order in a menu:** WordPerch's own first, then at most three from plugins and helpers, by name. More than three go under **More**.
- **Forms** are drawn by the app: words, a number, a choice, yes or no, a day, chapters, an order.
- **A job** is repeated short steps with a note between them, on the `server_job` table that exists. A restart costs one step. Stopping keeps
  what was done, as one change set.
- **More than one book:** the host stops at `make`, shows what will change, and goes on after a yes.
- **Chat and voice** get each action as a tool with the same name and form. One that changes, sends or costs something asks first, by
  the "the reader asked" rule in [the MCP record](mcp.md).
- **TV:** an action whose form needs typing opens on the phone. The others work with the remote.
- **What comes back** is a short line, a page, or a list of findings that open at their place.

## Pages

[#421](https://github.com/StevenBuglione/wordperch/issues/421). Interfaces `pages`, `page-news`. The tree in [Plugin UI as data](plugin-ui.md) stays, with new parts.

| New part | For | On a TV |
|---|---|---|
| `covers` | A row or grid of books | A row with one focus |
| `people`, `quote` | Someone in a book, with their words | 24 px or more |
| `picture` | A picture the server fetched and holds | The same |
| `table` | Up to 6 columns | The first two columns, the rest on opening |
| `chart` | Bars, a line, or a share of a whole, with its numbers as text | The same |
| `timeline`, `path` | Things in order | Left and right |
| `form` | Fields with checks the app does at once and the server repeats | Opens on the phone if it needs typing |
| `more` | Where a long list goes on | Loads as the focus nears it |

- **Places:** a page of its own, a card on Home, a book's page, a chapter's end, the TV's pause view. Readers move or hide what's on
  Home, and a new addition starts at the end.
- **In the pause view**, all of a reader's helpers share one pill, a plugin gets at most one, and neither replaces any.
- **While it's open:** the plugin says "this changed" on the event stream the app already holds, and the app asks for the page again. At most
  once a second.
- **Older apps** skip parts they don't know, as now. A place an app doesn't know isn't sent to it.
- **A plugin can't style anything.** It says what something is, and WordPerch draws it. The kit's check reads every page aloud, at the
  largest text and with a remote.

## Sending

[#424](https://github.com/StevenBuglione/wordperch/issues/424). Interfaces `sending`, `destinations`, `folder-writing`.

- **A destination** says its name, what it takes and what a person fills in. It appears under **Send to…** on a book, a selection or
  a list.
- **A file only when that person may download it.** The host checks before it opens the parcel, and the plugin can read that
  parcel and nothing else. If the format doesn't fit, the choice isn't offered.
- **Lists and catalogs** are made by the host from chosen books as HTML, CSV or Markdown, or drawn as a page.
- **A place that comes back** from an e-reader is treated as any other device's, by the rules in [reading offline](offline.md). It never moves
  a reader's place by itself when they've read further here.
- **Two samples without an account:** one saves to a folder the admin chose, one makes a printable list.

## What is stored

| What | Where it goes when the plugin is removed |
|---|---|
| A field's values, by book, and by reader if kept apart | The admin chooses: gone or kept as plain details |
| Change sets, before and after, 90 days | Stay, so they can still be undone |
| One changed row for each book, 90 days | The server's own, not the plugin's |
| Jobs and their notes | Gone |
| Each reader's yes to personal permissions | Gone |
| Connections and what a person filled in, sealed as today | Gone |

## Building blocks from plugins

A plugin can offer helpers something new to look at or work out (`blocks`), such as where a place lies on a map. The manifest holds its name,
its words for the sentence in each language, its fields and what it needs. A helper that uses one needs those permissions too, says the plugin's name, and
waits when the plugin is turned off.

## calibre's ideas against this contract

| Idea | How |
|---|---|
| Find duplicates | A helper |
| Count pages and words | `book-files`, `own-fields`, a job |
| Check a book | `book-files`, `book-making`, findings |
| Ordered reading lists | A helper |
| Split and join | `book-making` |
| Send to an e-reader | `destinations` |
| Catalogs | A list as a file |

All ten examples are written out in [their own page](creations-examples.md), each with its gaps.

**What calibre has and this doesn't:** changing the program itself. A calibre plugin can add any window and reach anything on the
computer. Here a plugin can't draw its own window, run a program outside its box or read a file it wasn't given. That is the price
of being safe to try, and of working on a phone and a TV. Editing the text inside a book is left for later.

## Alternatives considered

- **Version 3 with bigger records**: rejected. Every plugin that exists would have to be rebuilt for something new interfaces give.
- **Give plugins SQL, or the database read-only**: rejected. Neither the place nor who may see what can be kept there.
- **One big "library" permission**: rejected. Nobody can judge it, and reading state is more personal than titles.
- **Let a plugin show its own confirmation**: rejected. The question that protects someone can't be written by what it protects from.
- **Change right away and offer undo**: rejected for more than one book. Undo is for mistakes, not for finding out what it does.
- **Send every single change to plugins**: rejected. Adding 20,000 books would be 20,000 calls.
- **Give container programs the functions**: rejected for now, as above.
