"""Turn tracked project documentation into a searchable standalone reference."""
from html import escape
import json
from pathlib import Path
from shutil import copyfile
import posixpath
import re
from subprocess import check_output
from urllib.parse import unquote, urlsplit

from markdown_it import MarkdownIt
from mdit_py_plugins.tasklists import tasklists_plugin

ROOT = Path(__file__).resolve().parents[2]
REPO = "https://github.com/StevenBuglione/wordperch"
REVISION = check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
MD = MarkdownIt("commonmark", {"html": False}).enable(["table", "strikethrough"]).use(tasklists_plugin)
LINKS = {
    "Marketplace": "docs/v2.0/platform/plugin-marketplace.md",
    "Build a plugin": "docs/v2.0/platform/plugin-kit.md",
    "Account support": "docs/v2.0/intelligence/support.md",
    "Qualification": "docs/v2.0/intelligence/qualification.md",
    "Implementation": "docs/v2.0/intelligence/implementation.md",
    "Diagnostics": "docs/v2.0/platform/diagnostics.md",
    "Server manual": "deploy/server-manager.md",
    "Book formats": "docs/v2.0/platform/ebook-formats.md",
    "Offline reading": "docs/v2.0/platform/offline.md",
    "Backups": "docs/v2.0/platform/backup-storage.md",
    "Developer guide": "docs/contributing/README.md",
}


def output(path):
    return "ref-" + path[:-3].replace("/", "--") + ".html"


def category(path):
    if path.startswith("deploy/"):
        return "Installation"
    if "/intelligence/" in path:
        return "AI and study"
    if "plugin" in path or "extension-points" in path:
        return "Plugins"
    if "/platform/" in path:
        return "Platform"
    if path.startswith(("tools/", "apps/", "tests/", "docs/contributing/", "design/", "docs/site/")):
        return "Development"
    if "tv-redesign" in path or re.search(r"/\d\d-", path):
        return "Design history"
    return "Project"


def sources():
    files = check_output(["git", "ls-files", "-z", "--", "*.md"], cwd=ROOT).decode().split("\0")
    return [p for p in files if (ROOT / p).is_file() and (
        p.startswith(("docs/", "deploy/", "apps/", "design/", "tests/", "tools/"))
        or p in ("README.md", "PRIVACY.md"))]


def slugify(text):
    return re.sub(r"[^\w -]", "", text.strip().lower()).replace(" ", "-")


def relative(path, href, paths, image):
    if href.startswith("#"):
        return href
    url = urlsplit(href)
    if url.scheme or url.netloc:
        return "" if image else href if url.scheme in ("http", "https", "mailto") else "#"
    source = posixpath.normpath(posixpath.join(posixpath.dirname(path), unquote(url.path)))
    if source.startswith("../") or source.startswith("/"):
        return "#"
    anchor = "#" + url.fragment if url.fragment else ""
    if source + "/README.md" in paths:
        source += "/README.md"
    if source in paths:
        return output(source) + anchor
    if source.startswith("docs/images/") and image:
        return source.replace("/", "--")
    if image:
        return ""
    return f"{REPO}/blob/{REVISION}/{source}{anchor}"


def document(path, paths):
    text = (ROOT / path).read_text(encoding="utf-8")
    text = re.sub(r"<!--.*?-->", "", text, flags=re.S)
    if path == "README.md":
        text = "# WordPerch\n\n" + re.sub(r'<p align="center">.*?</p>|<h1 .*?</h1>', "", text, flags=re.S)
    tokens = MD.parse(text)
    title = Path(path).stem
    sections = []
    seen = set()
    current = ["", title, []]
    toc = []
    for i, token in enumerate(tokens):
        if token.type == "heading_open":
            heading = "".join(t.content for t in tokens[i+1].children if t.type in ("text", "code_inline"))
            base = slugify(heading) or "section"
            anchor = base
            n = 0
            while anchor in seen:
                n += 1
                anchor = f"{base}-{n}"
            token.attrSet("id", anchor)
            seen.add(anchor)
            if token.tag == "h1" and not sections:
                title = heading
            if token.tag in ("h1", "h2", "h3"):
                current = [anchor, heading, []]
                sections.append(current)
            if token.tag == "h2":
                toc.append(f'<a href="#{escape(anchor)}">{escape(heading)}</a>')
        if token.type == "inline":
            current[2].append(token.content)
            for child in token.children:
                if child.type == "link_open":
                    child.attrSet("href", relative(path, child.attrGet("href"), paths, False))
                if child.type == "image":
                    src = relative(path, child.attrGet("src"), paths, True)
                    if src:
                        child.attrSet("src", src)
                    else:
                        child.type, child.tag = "text", ""
    body = MD.renderer.render(tokens, MD.options, {})
    body = body.replace("<table>", '<div class="table"><table>').replace("</table>", "</table></div>")
    return title, body, toc, sections or [current]


def shortcuts(*items):
    return '<div class="links">' + "".join(f'<a href="{output(LINKS[k])}">{k} <span>→</span></a>' for k in items) + '</div>'


def catalog():
    items = json.loads((ROOT / "plugins/shelf/shelf.json").read_text())["items"]
    html = """<p>Plugins connect a WordPerch server to libraries, reference sources, media, backup storage and optional AI services. The server runs the plugin. Your devices display the results.</p>
<h2>Connect a library</h2><ol><li>As the administrator, open Your server in the web reader and choose Plugins. Look for Kavita or Stump.</li>
<li>Read the requested access, check the source and version, and approve only the permissions you intend to grant.</li>
<li>Open Libraries, choose the connector and follow the prompts. Test a book with a regular reader account. Check which books that reader can see.</li>
<li>To stop a connection, disable it in Plugins. Check its dependencies and back up your data before removing it.</li></ol>
<h2>Installing an AI connector</h2><p>Review the provider terms before choosing Get. On a qualified server, this can download a separate program, prepare a container and enable the connector for eligible readers. Each person still signs in separately. Removing a connector can affect other readers, so check the choice to keep or remove their sign-ins before proceeding.</p>
<h2>What’s on the shelf</h2><p>These entries come from the repository’s package catalog. Availability depends on server settings, installed versions and provider approval. An entry here does not activate a service.</p>"""
    for item in sorted(items, key=lambda x: (x["category"], x["name"])):
        label = " · Off by default" if item.get("offByDefault") else ""
        html += f'<details id="{escape(item["id"])}"><summary>{escape(item["name"])}{label}</summary><p>{escape(item["summary"])}</p>'
        for field, name in (("gets", "What you can do"), ("sees", "Information it can access"), ("know", "Before connecting")):
            if item.get(field):
                html += f"<strong>{name}</strong><ul>" + "".join(f"<li>{escape(v)}</li>" for v in item[field]) + "</ul>"
        html += "</details>"
    return html + shortcuts("Marketplace", "Build a plugin", "Backups", "Account support")


def intelligence():
    return """<p>Start with the book. You can read, cite a passage, keep your own notes and review saved cards without connecting a model. AI services are optional and start disabled.</p>
<h2>Ask about a passage</h2><ol><li>Select a sentence in an open book. Choose Explain or attach the selection to a chat.</li>
<li>Ask a specific question, such as “What does this phrase refer to?” Check which book and passage are attached before sending.</li>
<li>Open the cited passage to check the answer against the text. Save useful context to your notebook. Generated answers can contain mistakes.</li></ol>
<h2>Choose a provider</h2><p>First check the <a href="ref-docs--v2.0--intelligence--support.html">support matrix</a> for the account, task and kind of server. A personal account on your own server has different limits from a shared or hosted service. A chat result does not establish support for quizzes, recaps or voice.</p>
<p>On a qualified Linux server with rootless Podman, the administrator reviews the connector in Plugins, checks its permissions and provider terms, and enables only the approved service. Each reader connects their own account in Settings. A paired TV uses that reader’s connection. Use a phone to handle sign-in.</p>
<h2>What the connections do</h2><p>Claude and ChatGPT can support book chat, explanations, quizzes and recaps, with different evidence for each task. The ChatGPT connector is restricted to the installing administrator on their own server. OpenRouter uses a personal API key through OpenCode. The Antigravity connector is off by default. Voice availability has its own controls and checks.</p>
<p>A shelf listing is not a promise that a particular plan is approved. Check each row of the support matrix before connecting. On a public or commercial host, leave personal AI providers disabled.</p>
<h2>What leaves the device</h2><p>The server sends the question and relevant context to the selected service. This can include book excerpts and, for voice, audio. Charges or account limits may apply. Development diagnostics can retain sensitive text. Disconnect accounts in Settings when you finish.</p>
<h2>When a control is missing</h2><p>Check that the server administrator enabled the provider, that your own connection is valid and that the task is available on this server. The disposable demo blocks AI requests. It never needs your account.</p>""" + shortcuts("Account support", "Qualification", "Implementation", "Diagnostics")


def reference(out, shell):
    for file in check_output(["git", "ls-files", "-z", "docs/images/"], cwd=ROOT).decode().split("\0"):
        if file.endswith((".jpg", ".png")):
            copyfile(ROOT / file, out / file.replace("/", "--"))
    paths = set(sources())
    expected = {output(p) for p in paths}
    for stale in out.glob("ref-*.html"):
        if stale.name not in expected:
            stale.unlink()
    groups, index = {}, []
    for path in sorted(paths):
        title, body, toc, sections = document(path, paths)
        category_name = category(path)
        target = output(path)
        groups.setdefault(category_name, []).append((title, target))
        index.extend([title, heading, target + ("#" + anchor if anchor else ""), " ".join(parts)]
                     for anchor, heading, parts in sections)
        sidebar = '<aside><a href="reference.html">← All documentation</a><nav>' + "".join(toc) + '</nav></aside>'
        source = f'<a href="{REPO}/blob/{REVISION}/{escape(path)}">View Markdown ↗</a>'
        notice = '<p>Design history. Check the current implementation before relying on this plan.</p>' if category_name == "Design history" else ""
        content = f'<main class="guide reference">{sidebar}<article><div class="source">{category_name} · {source}</div>{notice}{body}</article></main>'
        (out / target).write_text(shell(escape(title), content))
    (out / "search.json").write_text(json.dumps(index, ensure_ascii=False))
    contents = f'<p>Browse {len(paths)} guides, technical references and project records. Search by title, topic or phrase.</p><input type="search" id="lookup" placeholder="Search all documentation…" aria-label="Search all documentation"><div id="matches" aria-live="polite"></div><div id="contents">'
    for name in ("Installation", "Plugins", "AI and study", "Platform", "Development", "Project", "Design history"):
        entries = groups[name]
        contents += f'<details><summary>{name} · {len(entries)}</summary><nav>' + "".join(
            f'<a href="{url}">{escape(title)}</a>' for title, url in sorted(entries)) + "</nav></details>"
    return contents + "</div>"
