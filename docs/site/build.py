# /// script
# dependencies = ["markdown-it-py==4.4.0", "mdit-py-plugins==0.8.0"]
# ///
"""Build portable public pages. Copy only explicitly approved assets."""
from argparse import ArgumentParser
from reference import catalog, intelligence, reference, sources, output, LINKS
from html import escape
import time
from pathlib import Path
from shutil import copyfile
from urllib.parse import urlsplit

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
REPO = "https://github.com/StevenBuglione/wordperch"

CAPTURES = {
    "start": ("library", "A library with books ready to open"),
    "books": ("adminLibraries", "Your server lists connected libraries and the choices for adding another"),
    "devices": ("tv", "The TV home screen with Continue Reading and the playback controls"),
    "plugins": ("adminPlugins", "The Plugins page separates installed connections from available ones"),
    "ai": ("selection", "A question about a highlighted passage and the answer with a link to its source"),
    "care": ("adminBackups", "The Backups page lists local backups and options for remote copies"),
}
FURTHER = {
    "start": ("Server manual", "Developer guide"),
    "read": ("Book formats", "Offline reading"),
    "care": ("Backups", "Diagnostics"),
    "books": ("Marketplace", "Book formats"),
    "privacy": ("Diagnostics", "Account support"),
}

PAGES = [
    ("start", "Set up your library", """
<p>WordPerch runs on a computer you control. The server holds your library and reading history. Open its web reader to read from another screen.</p>
<h2>Build the first beta</h2>
<p>For now, you’ll need a Linux computer with systemd, Git, Nix with flakes enabled and Flutter 3.50.3. Start with an empty folder for the checkout and a few books you can replace.</p>
<pre><code>git clone https://github.com/StevenBuglione/wordperch.git
cd wordperch
tools/release/bundle</code></pre>
<p>The command prints the filename and checksum. In <code>target/bundles</code>, choose the archive you just built. Replace the example filename below with its exact name.</p>
<pre><code>cd target/bundles
file=your-local-bundle.tar
tar -xf "$file" wordperch
./wordperch setup --file "$file" --unsigned</code></pre>
<p>Use <code>--unsigned</code> only for a bundle you built yourself. Keep the setup link private. Whoever opens it first controls the server. It expires after 15 minutes.</p>
<h2>Open your first book</h2>
<p>Choose a folder of DRM-free EPUBs and follow the link to create your account. Open Library, select a cover and start reading. The server checks the folder for new books every minute.</p>
<p>Already have a server? Open its address with <code>/reader/</code> at the end and sign in with your WordPerch account.</p>"""),
    ("books", "Add books and readers", """
<p>You can point WordPerch at a folder, import individual books, or connect a library server. Keep a separate copy of your originals.</p>
<h2>Use a folder</h2><p>On the server computer, run the following command with the folder you want to share. WordPerch reads the files in place.</p>
<pre><code>wordperch setup --books ~/Books</code></pre>
<h2>Import from another screen</h2><p>In the web reader, open <strong>Your server → Libraries</strong>. Choose a managed library to import files. For Kavita or Stump, select the corresponding connection and follow its prompts. A WordPerch sign-in and access to a source are separate.</p>
<h2>Share a library</h2><p>Give each person their own reader account. Invite them from the server’s account controls and have them use the invitation when signing in. Give them access only to the libraries you intend to share. Separate accounts keep notes, bookmarks and progress apart.</p>
<h2>A book is missing</h2><p>First check that the server can read the folder and the current reader has access. Try a DRM-free EPUB. Copy-protected files and Kindle formats cannot be opened directly.</p>"""),
    ("read", "Page, Focus and Listen", """
<p>Open a book and tap the page to reveal the reading controls. Choose the mode that suits the moment. Playback waits for you to press play.</p>
<h2>Page</h2><p>Read a full page. Use the text controls to change the type size, line spacing and colors. Open the contents to jump to another chapter.</p>
<h2>Focus</h2><p>Choose Focus and press play. Words appear one at a time. Start slowly, adjust the pace, and pause to go back over a sentence.</p>
<h2>Listen</h2><p>Select a voice available on your device and start playback. Follow the highlighted passage or pause and switch back to Page. Voice availability depends on the device and browser.</p>
<h2>Keep a passage</h2><p>Select a passage and save it with a note. Open Notes later to return to its place in the book. Use the same reader account and edition on another screen to pick up your progress.</p>"""),
    ("devices", "Connect another screen", """
<p>On a computer or tablet, open your server’s <code>/reader/</code> address in a browser. Sign in as the same reader and open the same edition.</p>
<h2>Phone and tablet</h2><p>For native clients, configure a private HTTPS address first. Run this on the server computer to see your connection details and QR code.</p><pre><code>wordperch connect</code></pre>
<p>Keep the address and pairing details private. If no QR code appears, check that the server has an HTTPS address reachable from the device.</p>
<h2>Android TV</h2><p>On a development installation, open the TV app and follow its pairing prompt on a signed-in screen. Use the directional buttons to move, Select to open and Back to return.</p>
<p>The mobile and TV apps are in testing. There are no public store downloads yet.</p>"""),
    ("care", "Backups and recovery", """
<p>Before updating, make a backup from Your server. Keep a copy off the server, alongside separate backups of your original books. Store the encryption key separately and protect access to it.</p>
<h2>Check the server</h2><pre><code>wordperch status
wordperch doctor</code></pre><p>Run these on the Linux computer where you installed the bundle. Check the address, storage and backup results. Read the suggested steps before making changes.</p>
<h2>After a failed update</h2><p>Check which version is running first. If you still need to go back to the previous installed build, run the following command and check the result.</p><pre><code>wordperch rollback
wordperch status</code></pre>
<p>Rolling back the program and restoring a backup are different operations. Verify your last reading position and recent notes before removing any copies.</p>
<h2>Privacy</h2><p>You can read without an AI account. Review any optional service before connecting it. Depending on your settings, providers can receive passages, prompts or audio. Never include private books, keys, invite codes or logs in a public issue.</p>"""),
    ("privacy", "Privacy and data", """
<p>This guide describes a local preview and the self-hosted reader. Before using another person’s server, ask who operates it, how long records are kept and how to request removal.</p>
<h2>Reading on your server</h2><p>The server saves account details, reading activity, notes, bookmarks and playback history. People with access to the server or backups may be able to read them. Devices may retain session information, downloaded books and unsynced changes. Sync your changes before clearing local data.</p>
<h2>Diagnostics and optional services</h2><p>The reader sends routine diagnostics to your server. Development mode can include searches, passages, prompts and transcripts. Operators may forward diagnostics to a collector. Optional library, speech and AI providers can receive content used by those features. Ask the operator before connecting them.</p>
<h2>Removing data</h2><p>Deleting a profile clears reading data but preserves the account, passkeys, permissions, sign-in email, credential audit and feedback. Contact your server operator about account removal and backup retention.</p>
<h2>The site and demo</h2><p>The guide loads its fonts, images and optional video from the site itself. Web servers may log requests. The local demo creates a temporary guest cookie and an isolated reader for 30 minutes. Close the private window afterwards. Keep personal data out of this preview.</p>"""),
    ("download", "Downloads", f"""
<p>The first public beta is in preparation. You can get the source today. Signed installers and app store downloads will appear here after verification.</p>
<h2>Linux server and web reader</h2><p>The Linux bundle includes the browser reader. Build it locally to try WordPerch on a Linux computer that uses systemd. You don’t need a separate download for the web reader.</p>
<div class="actions"><a class="button" href="start.html">Build from source</a><a href="{REPO}/releases">Check releases ↗</a></div>
<h2>iPhone and iPad</h2><p>The native app targets iOS and iPadOS 17 or later. App Store and TestFlight distribution are pending. In the meantime, use your server’s web reader.</p>
<h2>Android and TV</h2><p>The app targets phones, tablets and Android TV running Android 8 or later. Google Play testing is pending. No signing key or store credentials are needed to use the browser reader.</p>""")
]


def build(out, demo, film):
    out.mkdir(parents=True, exist_ok=True)
    if not film:
        (out / "wordperch.mp4").unlink(missing_ok=True)
    for name in ("inter.ttf", "newsreader.ttf", "Inter-OFL.txt", "Newsreader-OFL.txt"):
        copyfile(ROOT / "apps/flutter/assets" / name, out / name)
    copyfile(ROOT / "design/brand/web/brand/app-192.png", out / "icon.png")
    for name in ("page", "focus", "listen", "desktop"):
        copyfile(ROOT / f"docs/images/reader/{name}.png", out / f"{name}.png")
    for name in ("site.css", "site.js", "river.png"):
        copyfile(HERE / name, out / name)
    nav = [("index", "Overview"), ("start", "Docs"), ("plugins", "Plugins"), ("ai", "AI"), ("download", "Downloads")]

    def link(key, label, chosen):
        current = ' aria-current="page"' if key == chosen else ''
        return f'<a href="{key}.html"{current}>{label}</a>'

    def shell(title, content, slug="start"):
        active = slug if slug in dict(nav) else "start"
        header = '<header><a class="brand" href="index.html"><img src="icon.png" width="38" height="38" alt="">WordPerch</a><nav>' + ''.join(link(k, v, active) for k,v in nav) + '<a href="reference.html#lookup" aria-label="Search documentation" class="find"><svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="10" cy="10" r="7"/><path d="m15 15 6 6"/></svg></a></nav><a class="repo" href="reference.html">Reference ↗</a></header>'
        return f'''<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{title}{'' if slug=='index' else ' · WordPerch'}</title><link rel="icon" href="icon.png"><link rel="stylesheet" href="site.css"><script defer src="site.js"></script></head>
<body>{header}{content}<footer><span>WordPerch · 0.1.0 preview</span><a href="privacy.html">Privacy</a><a href="{REPO}">GitHub ↗</a></footer></body></html>'''

    articles = [*PAGES[:4], ("plugins", "Using plugins", catalog()), ("ai", "AI and your books", intelligence()),
                *PAGES[4:], ("reference", "All documentation", reference(out, shell))]
    for slug, title, body in [("index", "WordPerch", ""), *articles]:
        if slug == "index":
            primary = f'<a class="button" href="{escape(demo)}">Try the demo</a>' if demo else '<a class="button" href="start.html">Get started</a>'
            watch = '<button id="watch"><span aria-hidden="true">▶</span> Watch the trailer</button>' if film else '<a href="read.html">Explore the reader →</a>'
            movie = ''
            if film:
                copyfile(film, out / "wordperch.mp4")
                movie = '<dialog><button id="close">Close ×</button><video controls playsinline src="wordperch.mp4" preload="none" aria-label="WordPerch reading demonstration with on-screen instructions"></video><p>Recorded in WordPerch Studio using sample books and simulated displays. The soundtrack is instrumental. The moonlit illustration was generated with AI.</p><details><summary>Read the trailer transcript</summary><p>The words “Just one more page” appear over a moonlit river. On desktop, Resume opens The River Gate. On a tablet the reader turns the page, then taps for controls. On a phone, Focus advances one word at a time. In Listen, the reader presses play. A sample AI chat about a passage appears beside the notebook. On TV, the reader selects Focus with the remote. WordPerch. Your books. Three ways to read.</p></details></dialog>'
            content = (HERE / "home.html").read_text().replace("@actions", primary + watch).replace("@movie", movie)
        else:
            if slug in CAPTURES:
                scene, description = CAPTURES[slug]
                src = f"docs--images--guide--{scene}.png"
                figure = f'<figure><a href="{src}"><img src="{src}" alt="{description}"></a><figcaption>{description}. Studio example.</figcaption></figure>'
                body = body.replace("</p>", "</p>" + figure, 1)
            related = "".join(f'<a href="{output(LINKS[k])}">{k} →</a>' for k in FURTHER.get(slug, ()))
            side = ''.join(link(k,v,slug) for k,v,_ in articles)
            content = f'<main class="guide"><aside><label for="filter">Find a guide</label><input id="filter" type="search" placeholder="Search guides…"><nav>{side}</nav><p hidden id="empty">No matching guide</p></aside><article><h1>{title}</h1>{body}<div class="further">{related}<a href="reference.html">All documentation →</a></div></article></main>'
        (out / f"{slug}.html").write_text(shell(title, content, slug))


if __name__ == "__main__":
    parser = ArgumentParser()
    parser.add_argument("--out", type=Path, default=ROOT / "target/site")
    parser.add_argument("--demo")
    parser.add_argument("--watch", action="store_true", help="Rebuild when documentation or the shelf changes")
    parser.add_argument("--film", type=Path)
    args = parser.parse_args()
    if args.demo:
        url = urlsplit(args.demo)
        if not url.hostname or not (url.scheme == "https" or url.scheme == "http" and url.hostname == "127.0.0.1"):
            parser.error("Use an HTTPS demo or a loopback preview")
    def snapshot():
        paths = [ROOT / name for name in sources()]
        paths.extend([ROOT / "plugins/shelf/shelf.json", HERE / "home.html", HERE / "site.css", HERE / "site.js"])
        if args.film:
            paths.append(args.film)
        return {path: path.stat().st_mtime_ns for path in paths if path.is_file()}

    previous = {}
    while True:
        current = snapshot()
        if current != previous:
            build(args.out, args.demo, args.film)
            print(f"Built {len(sources())} reference pages in {args.out}", flush=True)
            previous = current
        if not args.watch:
            break
        time.sleep(2)
