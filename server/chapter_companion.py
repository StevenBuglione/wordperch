"""Reading-bound source packets and validated chapter visualizations."""

import hashlib
import re
import unicodedata


MAX_PASSAGES = 120
MAX_TEXT = 96_000
BOARD_FORMAT = 5
RELATIONSHIPS = ("parent", "sibling", "partner", "family", "ally", "rival", "member", "commands", "companion")


def reading_packet(data):
    if not isinstance(data, dict):
        raise ValueError("Open the book on your reading device first.")
    limits = {"edition": 160, "book": 300, "chapter": 200}
    for key, maximum in limits.items():
        value = data.get(key)
        if not isinstance(value, str) or not 0 < len(value.strip()) <= maximum:
            raise ValueError("The reading source is missing its book, edition or chapter.")
    passages = data.get("passages")
    if not isinstance(passages, list) or not 0 < len(passages) <= MAX_PASSAGES:
        raise ValueError("There are no readable passages in that scope yet.")
    cutoff = data.get("cutoff")
    if type(cutoff) is not int or cutoff < 1:
        raise ValueError("The reading position is unavailable.")
    end = -1
    sources = []
    total = 0
    for item in passages:
        if not isinstance(item, dict):
            raise ValueError("Invalid chapter passage.")
        start, next_end, text = item.get("start"), item.get("end"), item.get("text")
        if (type(start) is not int or type(next_end) is not int or not 0 <= start < next_end <= cutoff
                or start < end or not isinstance(text, str) or not text.strip() or len(text) > 4000
                or len(text.encode("utf-16-le")) != 2 * (next_end - start)):
            raise ValueError("A passage exceeds the confirmed reading boundary.")
        end = next_end
        total += len(text)
        if total > MAX_TEXT:
            raise ValueError("This reading scope is too large. Choose a single chapter.")
        sources.append({"id": f"p{len(sources) + 1}", "start": start, "end": end, "text": text})
    return {**{key: data[key].strip() for key in limits}, "cutoff": cutoff, "passages": sources,
            "complete": data.get("complete") is True and end == cutoff, "partial": data.get("partial") is True}


def folded(value):
    return " ".join(unicodedata.normalize("NFKC", value).casefold().split())


def cited(node, sources):
    source = node.get("source")
    passage = sources.get(source) if isinstance(source, str) else None
    quote = node.get("quote")
    if not passage or not isinstance(quote, str) or not 10 <= len(quote) <= 460:
        raise ValueError("Jeff couldn’t verify a passage for this visual.")
    offset = passage["text"].find(quote)
    if offset < 0:
        raise ValueError("Jeff couldn’t verify a passage for this visual.")
    start = passage["start"] + len(passage["text"][:offset].encode("utf-16-le")) // 2
    return {"quote": quote, "position": start, "passage": passage["id"]}


def label(value, limit):
    if not isinstance(value, str) or not value.strip() or len(value.strip()) > limit:
        raise ValueError("Jeff returned an invalid visual label.")
    return value.strip()


def build_scene(result, packet, kind):
    if not isinstance(result, dict) or not isinstance(result.get("nodes"), list) or not 1 <= len(result["nodes"]) <= 8:
        raise ValueError("Jeff couldn’t find enough grounded details for this visual.")
    sources = {item["id"]: item for item in packet["passages"]}
    nodes = []
    ids = {}
    for original in result["nodes"]:
        if not isinstance(original, dict):
            raise ValueError("Jeff returned an invalid chapter item.")
        key = original.get("id")
        if not isinstance(key, str) or not re.fullmatch(r"[A-Za-z0-9_-]{1,32}", key) or key in ids:
            raise ValueError("Jeff returned an invalid chapter item.")
        title = label(original.get("title"), 56)
        body = label(original.get("body"), 380)
        evidence = cited(original, sources)
        if packet.get("libraryOffsets"):
            for anchor in packet.get("anchors", []):
                if evidence["quote"] in anchor["text"]:
                    offset = anchor["text"].index(evidence["quote"])
                    evidence["readerPosition"] = anchor["start"] + len(anchor["text"][:offset].encode("utf-16-le")) // 2
                    break
        parent = original.get("parent") or ""
        relationship = original.get("relationship") or ""
        if not isinstance(parent, str) or not isinstance(relationship, str):
            raise ValueError("Jeff returned an invalid relationship.")
        if kind == "characters":
            # Named nodes must be present in their cited passage. A link needs direct
            # evidence naming both endpoints and independent provider verification.
            quote = folded(evidence["quote"])
            def names_person(name):
                return re.search(r"(?<!\w)" + re.escape(folded(name)) + r"(?!\w)", quote)
            if not names_person(title) or (parent and (parent not in ids or
                    relationship not in RELATIONSHIPS or not names_person(ids[parent]))):
                raise ValueError("Jeff couldn’t verify one of these characters or relationships.")
            if not parent and relationship:
                raise ValueError("Jeff returned a relationship without two characters.")
        elif parent or relationship:
            raise ValueError("A chapter recap must use events in reading order.")
        ids[key] = title
        nodes.append({"id": key, "title": title, "body": body, "parent": parent,
                      "relationship": relationship, **evidence})
    if kind == "recap":
        nodes.sort(key=lambda node: node["position"])
    scope = "Available passages" if packet["partial"] else "Full chapter" if packet["complete"] else "Read so far"
    return {"kind": kind, "title": "Chapter recap" if kind == "recap" else "Characters",
            "subtitle": f'{packet["book"]} · {packet["chapter"]} · {scope}'[:132],
            "source": {"title": packet["book"], "edition": packet["edition"], "chapter": packet.get("readerChapter",packet["chapter"]),
                       "cutoff": packet.get("readerCutoff",packet["cutoff"]), "libraryOffsets": packet.get("libraryOffsets",False)}, "nodes": nodes}


def cache_key(packet, kind, question):
    digest = hashlib.sha256()
    for value in (str(BOARD_FORMAT), kind, question, packet["edition"], packet["book"], packet["chapter"],
                  str(packet["cutoff"]), str(packet["complete"]), str(packet["partial"]),str(packet.get("libraryOffsets",False))):
        digest.update(value.encode())
        digest.update(b"\0")
    for passage in packet["passages"]:
        digest.update(str(passage["start"]).encode())
        digest.update(b"\0")
    for anchor in packet.get("anchors",[]):
        digest.update(str(anchor["start"]).encode())
        digest.update(b"\0")
        digest.update(anchor["text"].encode())
        digest.update(b"\0")
        digest.update(passage["text"].encode())
        digest.update(b"\0")
    return digest.hexdigest()[:32]


def library_packet(excerpt, packet):
    text = excerpt["excerpt"]
    sections = []
    start = 0
    limit = min(len(text), 94_000)
    for offset in range(0, limit, 2200):
        part = text[offset:min(offset+2200,limit)]
        end = start + len(part.encode("utf-16-le")) // 2
        if part.strip():
            sections.append({"id": f"p{len(sections)+1}", "start": start, "end": end, "text": part})
        start = end
    return {**packet, "chapter":excerpt["chapter"], "cutoff": start, "passages": sections, "complete": limit == len(text),
            "partial": limit < len(text), "libraryOffsets": True}
