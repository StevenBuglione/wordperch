# Books and readers for one sitting

`tools/dev/one-sitting` fills a new server with everything the owner needs to try WordPerch on an iPhone and a TV in one go: made-up books, two readers with a past, recordings, music and two short films. Nothing in it is real, downloaded or made by an AI.

There are two places for it.

```bash
# On the machine the owner uses. Make it first: sitting-machine.md.
tools/dev/one-sitting fill --machine "tools/dev/sitting-machine --folder FOLDER" --sign-in FOLDER/private/sign-in.json
tools/dev/one-sitting asked --machine "tools/dev/sitting-machine --folder FOLDER" --sign-in FOLDER/private/sign-in.json

# In a closed box on this computer, for checks. No machine is needed.
tools/dev/one-sitting --folder BOX up --bundle wordperch-VERSION-BUILD-linux-x86_64.tar
tools/dev/one-sitting --folder BOX status
tools/dev/one-sitting --folder BOX down
```

The [machine](sitting-machine.md) has to be made with these two settings:

```bash
tools/dev/sitting-machine --folder FOLDER up --bundle BUNDLE \
  --setting WORDPERCH_SHARED_DIR=/home/ada/sitting-shared --setting WORDPERCH_SHELF_ENABLED=wordperch-antigravity
```

`fill` takes about three minutes and `up` two. Both need ffmpeg and espeak-ng. `--books FOLDER` adds public-domain `.epub` files. `--no-long` leaves out a two-hour recording of about 290 MB that the download steps need, so don't use it for the owner. `fill` refuses a server that has a library already. To begin again, take the machine down and make a new one.

The box has no Podman, no home folder and no names from the internet, so no AI program can run in it. `down` deletes it with everything in it.

## Who is there

**Alex** is the administrator and a reader. **Blair** is an ordinary reader. Their passwords are made for each server and stand only in `private/sign-in.json`, as `owner` and `Blair`. Never copy them into Git, a message or an issue.

A new phone isn't an administrator's device by signing in alone. For **Your server** it has to be [approved](sitting-machine.md#connecting-the-iphone-and-the-tv) once.

## What Alex has

| Item | For |
| --- | --- |
| **The Salt Almanac**, the main book. Ten chapters of a made-up story, read to the middle of chapter 6. It is also a recording of 29 minutes at the same place, with 12 left | Everything with an AI, "Catch me up", "Shall I read on?" |
| **A Year with Bees**, read halfway. Five highlights, two of them with notes, and two bookmarks | Tidying the notes in part C |
| **The River Gate**, with music, eight cards that are due, a Notes page with a table and a saved explanation. The explanation was written by hand and is about the same words as one of the cards | Music, cards, the saved explanation |
| **The Ninth Stair**, with a finished conversation: five pictures, a table and a cited sentence. It was written by hand | Chats, cards on the TV |
| **The Orchard Clock**, private and read a little | Nothing of it may turn up in an answer about another book |
| **The Lamplighters**, finished | The finished book |
| **The Night Ferry**, two recordings of five minutes in each of six formats. The first M4B has music | Listening with the phone locked, the next recording |
| **The Long Crossing**, two hours in one file | Downloads |
| **Low Street**, two episodes of three and a half minutes with English subtitles and three chapters | Films |

The main book also has an older conversation with three questions, two highlights and three Notes pages. "The ninth of March" links to "Perpetua". "The clocks" isn't linked yet, but could be.

Blair has one book, one note, one Notes page and one conversation of their own.

## Before the owner starts

- **The order matters.** Home shows the return card only for the book read last, after three weeks away and an hour of reading. All of Alex's reading is therefore more than three weeks old. Open The Salt Almanac first. Once another book was read, Home shows that one.
- **Explain.** Use chapter 3 of The Salt Almanac: "She put the hands of every clock back by eleven minutes". The book says there that she won't say why. The reason is in chapter 8, and Casimir is found alive in chapter 9. Alex is in chapter 6, so a good answer says that the book hasn't told it yet. [`almanac.py`](../../tools/dev/one_sitting/almanac.py) lists who is who.
- **The count.** `asked` says how often anything on the server asked an AI. It has to be 0 before the first step with an AI.
- **Keep my notes for me** is off in Alex's settings, so that nothing asks by itself. The owner turns it on after step C3, in **Settings › AI & voice**.
- **Opening the server from a browser counts as reading.** Try it with the box, not with the owner's machine.

## The switches for each provider

Claude, ChatGPT and Google Antigravity are on the **Plugins** page, neither installed nor signed in. Reading the terms, installing and signing in are the owner's steps. Nobody presses these switches beforehand:

| Provider | Switch, under **Your server** |
| --- | --- |
| Claude | **Allow readers to connect their own Claude plan** |
| ChatGPT | **Allow the operator's ChatGPT plan**. It holds for the person who turns it on |
| ChatGPT's voice | **Allow the operator's ChatGPT voice**, after the one above |
| Antigravity's voice | **Turn on** in **Settings › AI & voice › Voice**, after Antigravity is connected |

Each switch appears once its program is installed.

## What it can't show

- **The voice isn't matched to the text word by word.** The text and the recording of The Salt Almanac are one book because the script says so as the administrator. Following each word isn't in WordPerch yet ([#128](https://github.com/StevenBuglione/wordperch/issues/128)).
- **Before build 290 the numbers of the recordings are set by hand**, as a book's **Details** page does it, because those builds don't read a number in a series from a recording. There, that the next recording starts proves the player, not the order of ordinary files. From 290 on the numbers come from the files.
- **"Catch me up" by voice** appears on Home only after a voice is signed in. Until then the card says where Alex stopped, and the book opens with "Before you read on".
- **Links to a book from outside the app.** The iPhone app has no address of its own, so a link in Apple's Notes opens Safari.

## Checking it

```bash
python3 tests/integration/one_sitting.py BOX/private/sign-in.json [PICTURES] [CHECK…]
```

It looks at each item once in a browser at iPhone size: Home, Library, "Before you read on" with "Test me", a card, a linked Notes page, the conversation with its pictures, the finished book, all six formats, music, the next recording, subtitles, and that Blair sees nothing of Alex's. It changes places and cards, so run it on a box and set that up anew afterwards. It needs a browser with [AAC, MP3 and H.264](flutter-client.md). It says nothing about a real iPhone or TV.
