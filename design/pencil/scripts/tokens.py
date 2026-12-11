"""Turn the Pencil variable export into design/kit/tokens.json (W3C design-token style) and check it.

Usage: python3 design/pencil/scripts/tokens.py [--check]
--check fails if tokens.json is out of date or a text/background pair misses its contrast floor.
"""
import hashlib, json, pathlib, sys

KIT = pathlib.Path(__file__).resolve().parents[2] / "kit"
SRC, OUT = KIT / "pencil-variables.json", KIT / "tokens.json"
TYPES = {"color": "color", "number": "number", "string": "string"}
# text token, background token, minimum ratio (WCAG AA: 4.5 body, 3.0 large or non-text)
PAIRS = [("color.text.1", "color.canvas", 4.5), ("color.text.2", "color.canvas", 4.5),
         ("color.text.3", "color.canvas", 4.5), ("color.text.4", "color.canvas", 3.0),
         ("color.text.on-primary", "color.primary", 4.5), ("color.text.1", "color.raised", 4.5),
         ("color.text.3", "color.raised", 4.5), ("color.position", "color.canvas", 3.0)]


def build(src):
    out = {"$schema": "https://www.designtokens.org/tr/drafts/format/", "$themes": src["themes"]}
    for name, d in sorted(src["variables"].items()):
        node = out
        for part in name.split("."):
            node = node.setdefault(part, {})
        node["$type"] = "dimension" if d["type"] == "number" and not name.startswith(("motion", "focus", "type.reading.line")) else TYPES[d["type"]]
        v = d["value"]
        if isinstance(v, list):
            node["$value"] = v[0]["value"]
            node["$extensions"] = {"wordperch.themed": [{"theme": e["theme"], "value": e["value"]} for e in v]}
        else:
            node["$value"] = v
    out["$extensions"] = {"wordperch.source": {"file": "docs/tv-redesign/pen/Wordperch-TV-v2.pen",
                                                "sha256": hashlib.sha256(SRC.read_bytes()).hexdigest()}}
    return out


def rgba(h):
    h = h.lstrip("#"); h = h + "FF" if len(h) == 6 else h
    return [int(h[i:i + 2], 16) / 255 for i in (0, 2, 4, 6)]


def over(fg, bg):
    a = fg[3]
    return [fg[i] * a + bg[i] * (1 - a) for i in range(3)] + [1]


def lum(c):
    f = lambda x: x / 12.92 if x <= 0.03928 else ((x + 0.055) / 1.055) ** 2.4
    return 0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])


def contrast(src):
    fails, rows = [], []
    for mode in src["themes"]["mode"]:
        val = lambda k: next(e["value"] for e in src["variables"][k]["value"] if e["theme"]["mode"] == mode)
        canvas = rgba(val("color.canvas"))
        for t, b, floor in PAIRS:
            bg = over(rgba(val(b)), canvas)
            fg = over(rgba(val(t)), bg)
            l1, l2 = sorted([lum(fg), lum(bg)], reverse=True)
            r = (l1 + 0.05) / (l2 + 0.05)
            rows.append(f"{mode:9} {t:22} on {b:14} {r:5.2f} (min {floor})")
            if r < floor:
                fails.append(rows[-1])
    return rows, fails


def main():
    src = json.loads(SRC.read_text())
    text = json.dumps(build(src), indent=2) + "\n"
    rows, fails = contrast(src)
    if "--check" in sys.argv:
        if not OUT.exists() or OUT.read_text() != text:
            fails.append("tokens.json is out of date: run design/pencil/scripts/tokens.py")
    else:
        OUT.write_text(text)
    print("\n".join(rows))
    if fails:
        print("\nFAIL\n" + "\n".join(fails)); sys.exit(1)
    print(f"\nok: {len(src['variables'])} tokens, {len(rows)} contrast pairs")


main()
