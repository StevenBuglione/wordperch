"""The EPUB resources used by the Wordperch text reader, with a short-lived range cache."""
from collections import OrderedDict
import hashlib
import io
import posixpath
import re
import threading
import time
from urllib.parse import unquote, urlsplit
import xml.etree.ElementTree as ET
import zipfile

TEXT_RESOURCE = re.compile(r"\.(opf|xml|xhtml|html?|ncx)$", re.I)
MAX_TEXT = 64 * 1024 * 1024
MAX_COVER = 5 * 1024 * 1024


def cover_paths(source):
    container = ET.fromstring(source.read("META-INF/container.xml"))
    root = container.find(".//{*}rootfile")
    if root is None:
        raise ValueError("Missing EPUB package")
    package = root.attrib["full-path"]
    opf = ET.fromstring(source.read(package))
    items = opf.findall(".//{*}manifest/{*}item")
    cover_ids = {m.get("content") for m in opf.findall(".//{*}metadata/{*}meta") if m.get("name", "").lower() == "cover"}
    return {posixpath.normpath(posixpath.join(posixpath.dirname(package), unquote(urlsplit(item.get("href", "")).path)))
              for item in items if "cover-image" in item.get("properties", "").split() or item.get("id") in cover_ids}


def compact_epub(data):
    target = io.BytesIO()
    with zipfile.ZipFile(io.BytesIO(data)) as source, zipfile.ZipFile(target, "w") as out:
        resources = [i for i in source.infolist() if TEXT_RESOURCE.search(i.filename)]
        if sum(i.file_size for i in resources) > MAX_TEXT:
            raise ValueError("EPUB text is too large")
        covers = cover_paths(source)
        # Fixed ZIP timestamps keep the transfer digest stable across cache evictions.
        out.writestr(zipfile.ZipInfo("mimetype"), b"application/epub+zip")
        for info in source.infolist():
            if TEXT_RESOURCE.search(info.filename) or (info.filename in covers and info.file_size <= MAX_COVER):
                out.writestr(zipfile.ZipInfo(info.filename), source.read(info), compress_type=zipfile.ZIP_DEFLATED, compresslevel=5)
    return target.getvalue()


class ReaderCopies:
    def __init__(self):
        self.entries = OrderedDict()
        self.lock = threading.Lock()

    def get(self, key, load):
        with self.lock:
            found = self.entries.get(key)
            if found and time.monotonic() - found[0] < 180:
                self.entries.move_to_end(key)
                return found[1:]
        original, edition = load()
        data = compact_epub(original)
        digest = hashlib.sha256(data).hexdigest()
        with self.lock:
            self.entries[key] = (time.monotonic(), data, edition, digest)
            self.entries.move_to_end(key)
            while len(self.entries) > 1 and sum(len(v[1]) for v in self.entries.values()) > 32 * 1024 * 1024:
                self.entries.popitem(last=False)
        return data, edition, digest


def chapter_excerpt(data, requested, *, entire=False):
    """Resolve a chapter label through the EPUB TOC and optional spine span."""
    def path_from(base, href):
        target = urlsplit(href)
        if target.scheme or target.netloc:
            return ""
        return posixpath.normpath(posixpath.join(posixpath.dirname(base), unquote(target.path)))

    def chapter_key(value):
        value = " ".join(value.casefold().split())
        value = re.sub(r"^(?:chapter|ch\.)\s+", "", value)
        return str(int(value)) if value.isascii() and value.isdigit() else value

    def xml(archive, name, max_bytes):
        if archive.getinfo(name).file_size > max_bytes:
            raise ValueError("EPUB document is too large")
        return ET.fromstring(archive.read(name))

    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        package = xml(archive, "META-INF/container.xml", 128_000).find(".//{*}rootfile").attrib["full-path"]
        opf = xml(archive, package, 2_000_000)
        manifest = opf.findall(".//{*}manifest/{*}item")
        links = []
        nav = next((i for i in manifest if "nav" in i.get("properties", "").split()), None)
        ncx = next((i for i in manifest if i.get("media-type") == "application/x-dtbncx+xml"), None)
        if nav is not None:
            name = path_from(package, nav.attrib["href"])
            toc = next((n for n in xml(archive, name, 2_000_000).findall(".//{*}nav")
                        if any(k.endswith("}type") and "toc" in v.split() for k, v in n.attrib.items())), None)
            if toc is not None:
                links = [(" ".join("".join(a.itertext()).split()), a.attrib["href"], name)
                         for a in toc.findall(".//{*}a") if a.get("href")]
        if not links and ncx is not None:
            name = path_from(package, ncx.attrib["href"])
            for point in xml(archive, name, 2_000_000).findall(".//{*}navPoint"):
                content = point.find("{*}content")
                label = point.findtext("{*}navLabel/{*}text")
                if label and content is not None and content.get("src"):
                    links.append((label, content.attrib["src"], name))
        targets = [(label, path_from(base, href), unquote(urlsplit(href).fragment)) for label, href, base in links]
        found = [index for index, (label, _, _) in enumerate(targets) if chapter_key(label) == chapter_key(requested)]
        if len(found) != 1:
            return None
        index = found[0]
        label, name, anchor = targets[index]
        if entire:
            resources = {item.attrib["id"]: path_from(package, item.attrib["href"]) for item in manifest}
            spine = [resources.get(item.attrib.get("idref")) for item in opf.findall(".//{*}spine/{*}itemref")]
            if name not in spine:
                return None
            first = spine.index(name)
            following = next(((part, fragment) for _, part, fragment in targets[index+1:]
                              if part in spine and (spine.index(part) > first or
                                                   part == name and fragment and fragment != anchor)), None)
            last = spine.index(following[0]) if following else first
            sections = []
            for path in spine[first:last+1]:
                if not path:
                    continue
                begin = anchor if path == name else ""
                end = following[1] if following and path == following[0] else None
                if end == "":
                    break
                body = xml(archive, path, 4_000_000).find(".//{*}body")
                if body is None:
                    continue
                reading = not begin
                stopped = False
                def collect_section(node):
                    nonlocal reading, stopped
                    if stopped:
                        return
                    if node.get("id") and node.get("id") == end:
                        stopped = True
                        return
                    if node.get("id") and node.get("id") == begin:
                        reading = True
                    kind = node.tag.rsplit("}", 1)[-1]
                    if kind in ("script", "style", "nav", "aside"):
                        return
                    if reading and kind in {"p", "blockquote", "h1", "h2", "h3", "li"} and not any(
                            item.get("id") == end for item in node.iter() if item is not node and end):
                        text = " ".join("".join(node.itertext()).split())
                        if text:
                            sections.append(text)
                        return
                    for child in node:
                        collect_section(child)
                collect_section(body)
                if begin and not reading or end and not stopped:
                    return None
            text = "\n\n".join(sections)
            return {"chapter": label, "excerpt": text} if text else None
        body = xml(archive, name, 4_000_000).find(".//{*}body")
        if body is None:
            return None
        passages = []
        next_anchor = {fragment for other, part, fragment in targets if other != label and part == name and fragment}
        reading = not anchor
        blocks = {"p", "blockquote", "h1", "h2", "h3", "li"}
        def collect(node):
            nonlocal reading
            if node.get("id") == anchor and anchor:
                reading = True
            elif reading and node.get("id") in next_anchor:
                reading = False
                return
            kind = node.tag.rsplit("}", 1)[-1]
            if kind in ("script", "style", "nav", "aside"):
                return
            if reading and kind in blocks:
                text = " ".join("".join(node.itertext()).split())
                if text:
                    passages.append(text)
            else:
                for child in node:
                    collect(child)
        collect(body)
        text = "\n\n".join(passages)
        if len(text) > 14_000:
            text = text[:8000].rsplit("\n\n", 1)[0] + "\n\n[…]\n\n" + text[-5500:].split("\n\n", 1)[-1]
        return {"chapter": label, "excerpt": text} if text else None
