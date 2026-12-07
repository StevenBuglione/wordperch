"""Serve prepared TV editions using the authenticated library and its verified bookmark."""

import json
import re
from pathlib import Path


def response(root, path, edition, position):
    match = re.fullmatch(
        r"/tv/editions/([0-9]{1,32})(?:/([a-f0-9]{64})/(art|chapter)/([A-Za-z0-9_-]{1,120}))?",
        path,
    )
    if not (root and edition and match and re.fullmatch(r"[a-f0-9]{64}", edition)):
        return None
    if match[2] and match[2] != edition:
        return None
    folder = Path(root) / match[1] / edition
    index = folder / "index.json"
    if not index.is_file():
        return None
    data = json.loads(index.read_bytes())
    if data["edition"] != edition:
        return None
    verified = position if position and position.get("edition") == edition else {}
    offset = verified.get("textOffset", 0)
    offset = offset if type(offset) is int and offset >= 0 else 0
    allowed = {name for name, reveal in data["art"].items() if 0 <= reveal <= offset}
    if match[3] == "art":
        if match[4] not in allowed:
            return None
        return (folder / (match[4] + ".webp")).read_bytes(), "image/webp"
    if match[3] == "chapter":
        if not any(str(block["start"]) == match[4] for s in data["sections"] for block in s.get("blocks", [s])):
            return None
        return (folder / (match[4] + ".json")).read_bytes(), "application/json"
    manifest = {k: data[k] for k in ("edition", "count")}
    sections = [{**s, "image": s.get("image") if s.get("image") in allowed else ""} for s in data["sections"]]
    manifest.update(
        sections=sections,
        title=data.get("title", ""),
        backdrop=data.get("backdrop", "") if data.get("backdrop") in allowed else "",
        hero=data["hero"] if data["hero"] in allowed else "",
        people=[p for p in data["people"] if p["image"] in allowed],
        position={
            k: verified[k]
            for k in ("index", "spine", "textOffset", "wpm", "savedAt", "chapter")
            if k in verified
        },
    )
    return manifest, "application/json"
