#!/usr/bin/env python3
"""Compare the built screens with the prototype boards and score how closely they match.

Two steps:

  measure   Read the prototype's HTML exports (local only) and write every board's text, with its
            position and style, to design/parity/boards/. Those files hold no images and are committed,
            so CI can check text, layout and type without the private prototype.

  compare   Read the catalog's renders (`:ui:catalog:render` writes <device>-<screen>.png and .json)
            and score each screen against its board:
              coverage    share of the board's text the screen shows
              position    how close the matching text sits (1 = same place)
              typography  size, weight, family and colour of the matching text
              pixels      SSIM of the whole screen, when the prototype PNGs are available
            It writes build/parity/report.html (prototype, build and difference side by side, with
            every missing or mistyped text listed) and build/parity/scores.json. The report shows
            private covers, so it stays on this machine.

  --check   fails when any screen scores lower than design/kit/parity.json by more than 0.02.
  --update  records the current scores as that baseline.

Text, layout and type need only Python; pixels and the report also need numpy, Pillow and
scikit-image, and measuring needs Playwright. tools/design/parity.nix provides all of them.
"""
from __future__ import annotations

import argparse
import difflib
import html
import json
import math
import re
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BOARDS = ROOT / "design" / "parity" / "boards"
BASELINE = ROOT / "design" / "kit" / "parity.json"
PROTOTYPE = ROOT / "docs" / "tv-redesign" / "pen" / "local-library"

# The prototype's device rows, as (tv, web, tablet, phone) board ids, under the catalog's screen keys.
ROWS = {
    "home": ("Home", ("W0Rane", "ojQtV", "wBr5L", "w7rHm")),
    "library": ("Library", ("R462r", "lfhSD", "yx9LA", "HCOPO")),
    "search": ("Search", ("sjOYb", "xmPO1", "RDifF", "KTXNd")),
    "book": ("Book", ("V3cR5", "xuuRp", "ORMce", "vGBcf")),
    "reader": ("Reader", ("qAchL", "qhPTE", "sAGAf", "nEA7V")),
    "reader-controls": ("Reader controls", ("aK5Yz", "g4MIa", "uvlmb", "v14RM")),
    "display": ("Display settings", ("IFFaN", "hAUOh", "lqcTb", "gt6Qp")),
    "notebook": ("Notebook", ("nncxF", "f0gPwJ", "WI5dJ", "b1UTPy")),
    "settings": ("Settings", ("jPWCF", "m09HGl", "c3xAU", "ZQdSq")),
    "sign-in": ("Sign in", ("nqoLy", "cJVvl", "Go5MA", "y4yYSC")),
    "errors": ("Empty, offline and errors", ("d418Y", "idFaH", "Gapzs", "g1swTP")),
    "loading": ("Loading", ("PkWV1", "hzKUg", "MFt8m", "Sc72y")),
}
DEVICES = {"tv": (0, 1920, 1080), "tablet": (2, 1194, 834), "phone": (3, 402, 874)}
WEIGHTS = {"coverage": 0.3, "position": 0.2, "typography": 0.2, "pixels": 0.3}
# A screen is at prototype quality when it scores this and shows nearly all of the board's text.
BAR = {"score": 0.85, "coverage": 0.9}
TOLERANCE = 0.02


def board_id(key: str, device: str) -> str:
    return ROWS[key][1][DEVICES[device][0]]


def board_png(prototype: Path, key: str, device: str) -> Path:
    bid = board_id(key, device)
    return prototype / ("v3-frames" if device == "tv" else "devices/png") / f"{bid}.png"


# ---------------------------------------------------------------------------------------- measure

MEASURE_JS = """() => {
  const out = [], walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  while (walk.nextNode()) {
    const node = walk.currentNode, text = node.textContent.replace(/\\s+/g, ' ').trim();
    if (!text) continue;
    const range = document.createRange(); range.selectNodeContents(node);
    const box = range.getBoundingClientRect(), el = node.parentElement, cs = getComputedStyle(el);
    if (box.width < 1 || box.height < 1 || cs.visibility === 'hidden' || +cs.opacity === 0) continue;
    let layer = el, name = '';
    while (layer && !name) { name = layer.dataset ? (layer.dataset.pencilName || '') : ''; layer = layer.parentElement; }
    out.push({text, x: box.x, y: box.y, w: box.width, h: box.height, size: parseFloat(cs.fontSize),
              weight: parseInt(cs.fontWeight), family: cs.fontFamily.split(',')[0].replace(/["']/g, '').trim(), italic: cs.fontStyle === 'italic',
              color: cs.color, layer: name});
  }
  return out;
}"""


def measure(prototype: Path) -> None:
    from playwright.sync_api import sync_playwright

    BOARDS.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as p:
        browser = p.chromium.launch()
        for key in ROWS:
            for device, (_, width, height) in DEVICES.items():
                bid = board_id(key, device)
                source = prototype / "prototype" / "hs" / f"{bid}.html"
                if not source.is_file():
                    print(f"  no export for {device}-{key} ({bid})", file=sys.stderr)
                    continue
                page = browser.new_page(viewport={"width": width, "height": height})
                page.goto(source.as_uri())
                page.wait_for_load_state("networkidle")
                page.evaluate("document.fonts.ready")
                # The device's own status bar clock is the system's, not ours.
                texts = [t for t in page.evaluate(MEASURE_JS)
                         if not (t["text"] == "9:41" and t["layer"] == "Time")
                         and t["x"] + t["w"] > 0 and t["y"] + t["h"] > 0 and t["x"] < width and t["y"] < height]
                for t in texts:
                    for k in ("x", "y", "w", "h"):
                        t[k] = round(t[k], 1)
                page.close()
                out = {"board": bid, "row": ROWS[key][0], "device": device, "width": width, "height": height, "texts": texts}
                (BOARDS / f"{device}-{key}.json").write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n")
                print(f"measured {device}-{key}: {len(texts)} texts")
        browser.close()


# ---------------------------------------------------------------------------------------- compare

def norm(text: str) -> str:
    text = text.replace("’", "'").replace("‘", "'").replace("“", '"').replace("”", '"')
    text = text.replace("…", "...").replace(" ", " ").replace(" ", " ").replace(" ", " ")
    return re.sub(r"\s+", " ", text).strip().lower()


def rgb(color: str) -> tuple[float, float, float, float]:
    nums = [float(n) for n in re.findall(r"[\d.]+", color or "")]
    if len(nums) < 3:
        return (0, 0, 0, 1)
    return (nums[0], nums[1], nums[2], nums[3] if len(nums) > 3 else 1.0)


def match(board: list[dict], built: list[dict]) -> list[tuple[dict, dict | None, str]]:
    """Pairs each board text with the built text that shows it: the same words, words that contain
    it (the build joined two runs), or close words; nearest first when several are equal."""
    used: set[int] = set()
    pairs: list[tuple[dict, dict | None, str]] = []
    built_norm = [norm(b["text"]) for b in built]
    order = sorted(range(len(board)), key=lambda i: -len(board[i]["text"]))
    found: dict[int, tuple[dict | None, str]] = {}
    for i in order:
        t = board[i]
        n = norm(t["text"])

        def nearest(candidates):
            return min(candidates, key=lambda j: math.hypot(built[j]["x"] - t["x"], built[j]["y"] - t["y"]))

        exact = [j for j, b in enumerate(built_norm) if b == n and j not in used]
        if exact:
            j = nearest(exact)
            used.add(j)
            found[i] = (built[j], "exact")
            continue
        inside = [j for j, b in enumerate(built_norm) if len(n) >= 2 and n in b]
        if inside:
            found[i] = (built[nearest(inside)], "part")
            continue
        close = [(difflib.SequenceMatcher(None, n, b).ratio(), j) for j, b in enumerate(built_norm) if j not in used]
        close = [c for c in close if c[0] >= 0.75]
        if close:
            j = max(close)[1]
            used.add(j)
            found[i] = (built[j], "close")
            continue
        found[i] = (None, "missing")
    for i, t in enumerate(board):
        pairs.append((t, *found[i]))
    return pairs


def typography(t: dict, b: dict) -> tuple[float, list[str]]:
    faults = []
    if "size" not in b:
        return 0.0, ["no style"]
    if abs(t["size"] - b["size"]) > max(1.0, 0.06 * t["size"]):
        faults.append(f"size {b['size']:g} not {t['size']:g}")
    if abs(int(t["weight"]) - int(b["weight"])) >= 100:
        faults.append(f"weight {b['weight']} not {t['weight']}")
    want = "Newsreader" if "newsreader" in t["family"].lower() else "Inter"
    if b.get("family") != want:
        faults.append(f"{b.get('family')} not {want}")
    elif "italic" in t and bool(t["italic"]) != bool(b.get("italic")):
        faults.append("italic" if b.get("italic") else "not italic")
    tc, bc = rgb(t["color"]), rgb(b["color"])
    # Compare the colour as it shows over a dark canvas, so a white at 60% matches a grey.
    seen = lambda c: [c[k] * c[3] + 10 * (1 - c[3]) for k in range(3)]
    if math.dist(seen(tc), seen(bc)) > 40:
        faults.append(f"colour {b['color']} not {t['color']}")
    return 1 - len(faults) / 4, faults


def score_texts(board: dict, built: list[dict]) -> dict:
    texts = board["texts"]
    if not texts:
        return {"coverage": 1.0, "position": 1.0, "typography": 1.0, "pairs": []}
    pairs = match(texts, built)
    tolerance = 0.02 * board["width"]
    shown, positions, types, rows = 0.0, [], [], []
    for t, b, kind in pairs:
        row = {"text": t["text"], "kind": kind, "board": t, "built": b, "faults": []}
        if b is not None:
            shown += 1.0 if kind in ("exact", "part") else 0.8
            if kind != "part":
                d = math.hypot(b["x"] - t["x"], b["y"] - t["y"])
                positions.append(max(0.0, 1 - d / (4 * tolerance)))
                row["offset"] = round(d)
            s, faults = typography(t, b)
            types.append(s)
            row["faults"] = faults
        rows.append(row)
    return {
        "coverage": shown / len(texts),
        "position": sum(positions) / len(positions) if positions else 0.0,
        "typography": sum(types) / len(types) if types else 0.0,
        "pairs": rows,
    }


def score_pixels(proto_png: Path, built_png: Path, out: Path, name: str) -> float:
    import numpy as np
    from PIL import Image
    from skimage.metrics import structural_similarity

    a = Image.open(proto_png).convert("RGB")
    b = Image.open(built_png).convert("RGB")
    if b.size != a.size:
        b = b.resize(a.size, Image.LANCZOS)
    # Halve both, so the score follows layout and tone rather than antialiasing and font hinting.
    small = (a.width // 2, a.height // 2)
    ga = np.asarray(a.resize(small, Image.LANCZOS).convert("L"), dtype=np.float64)
    gb = np.asarray(b.resize(small, Image.LANCZOS).convert("L"), dtype=np.float64)
    ssim = structural_similarity(ga, gb, data_range=255)
    diff = np.abs(np.asarray(a, dtype=np.int16) - np.asarray(b, dtype=np.int16)).sum(axis=2)
    heat = np.clip(diff * 1.5, 0, 255).astype(np.uint8)
    rgbh = np.stack([heat, (heat * 0.35).astype(np.uint8), np.zeros_like(heat)], axis=2)
    Image.fromarray(rgbh).save(out / f"{name}-diff.png")
    return float(max(0.0, ssim))


def boxes(png: Path, rects: list[tuple[dict, str]], dest: Path) -> None:
    from PIL import Image, ImageDraw

    image = Image.open(png).convert("RGB")
    draw = ImageDraw.Draw(image, "RGBA")
    colours = {"ok": (60, 200, 120, 255), "fault": (240, 180, 40, 255), "missing": (240, 70, 70, 255), "extra": (90, 150, 255, 255)}
    width = 2 if image.width > 1000 else 1
    for r, kind in rects:
        if r["w"] <= 0 or r["h"] <= 0:
            continue
        draw.rectangle([r["x"], r["y"], r["x"] + r["w"], r["y"] + r["h"]], outline=colours[kind], width=width)
    image.save(dest)


def compare(built_dir: Path, prototype: Path | None, out: Path) -> dict:
    out.mkdir(parents=True, exist_ok=True)
    images = out / "img"
    if images.exists():
        shutil.rmtree(images)
    images.mkdir()
    pixels_ok = prototype is not None and prototype.is_dir()
    if pixels_ok:
        try:
            import numpy, PIL, skimage  # noqa: F401
        except ImportError:
            print("numpy, Pillow or scikit-image missing: scoring text only (see tools/design/parity.nix)", file=sys.stderr)
            pixels_ok = False
    results: dict[str, dict] = {}
    for device in DEVICES:
        for key in ROWS:
            name = f"{device}-{key}"
            board_file = BOARDS / f"{name}.json"
            if not board_file.is_file():
                continue
            board = json.loads(board_file.read_text())
            built_json = built_dir / f"{name}.json"
            built = json.loads(built_json.read_text()) if built_json.is_file() else None
            if built is None:
                results[name] = {"built": False, "score": 0.0, "coverage": 0.0, "position": 0.0, "typography": 0.0}
                continue
            s = score_texts(board, built)
            entry = {"built": True, "coverage": s["coverage"], "position": s["position"], "typography": s["typography"]}
            proto_png = board_png(prototype, key, device) if prototype else None
            built_png = built_dir / f"{name}.png"
            if pixels_ok and proto_png and proto_png.is_file() and built_png.is_file():
                entry["pixels"] = score_pixels(proto_png, built_png, images, name)
                ok = lambda r: "ok" if not r["faults"] else "fault"
                boxes(proto_png, [(r["board"], ok(r) if r["built"] else "missing") for r in s["pairs"]], images / f"{name}-proto.png")
                matched = {id(r["built"]) for r in s["pairs"] if r["built"] is not None}
                boxes(built_png, [(b, "ok" if id(b) in matched else "extra") for b in built], images / f"{name}-built.png")
            parts = {k: entry[k] for k in WEIGHTS if k in entry}
            total = sum(WEIGHTS[k] for k in parts)
            entry["score"] = sum(WEIGHTS[k] * v for k, v in parts.items()) / total
            entry["pairs"] = s["pairs"]
            entry["extra"] = [b["text"] for b in built if all(r["built"] is not b for r in s["pairs"])]
            results[name] = entry
    return results


def rounded(results: dict) -> dict:
    keep = ("score", "coverage", "position", "typography", "pixels")
    return {n: {k: round(v[k], 3) for k in keep if k in v} for n, v in sorted(results.items())}


def report(results: dict, out: Path) -> Path:
    def pct(v):
        return "–" if v is None else f"{round(v * 100)}"

    def cell(v):
        if v is None:
            return '<td class="na">–</td>'
        hue = int(max(0.0, min(1.0, (v - 0.4) / 0.55)) * 120)
        return f'<td style="background:hsl({hue} 55% 22%)">{pct(v)}</td>'

    head = "".join(f"<th>{d}</th>" for d in DEVICES)
    summary = []
    for key in ROWS:
        row = [f"<th><a href='#{key}'>{html.escape(ROWS[key][0])}</a></th>"]
        for device in DEVICES:
            r = results.get(f"{device}-{key}")
            row.append(cell(r["score"] if r and r.get("built") else (0.0 if r else None)))
        summary.append("<tr>" + "".join(row) + "</tr>")
    sections = []
    for key in ROWS:
        for device in DEVICES:
            name = f"{device}-{key}"
            r = results.get(name)
            if not r:
                continue
            title = f"{html.escape(ROWS[key][0])} · {device}"
            if not r.get("built"):
                sections.append(f"<section id='{key}' ><h2>{title}</h2><p class='na'>Not built yet.</p></section>")
                continue
            meets = r["score"] >= BAR["score"] and r["coverage"] >= BAR["coverage"]
            stats = " · ".join(f"{k} <b>{pct(r.get(k))}</b>" for k in ("score", "coverage", "position", "typography", "pixels"))
            imgs = ""
            if (out / "img" / f"{name}-proto.png").is_file():
                imgs = "<div class='imgs'>" + "".join(
                    f"<figure><img src='img/{name}-{part}.png' loading='lazy'><figcaption>{label}</figcaption></figure>"
                    for part, label in (("proto", "Prototype (green matched, amber mistyped, red missing)"),
                                        ("built", "Build (blue: not in the prototype)"), ("diff", "Difference")))
                imgs += "</div>"
            missing = [p for p in r["pairs"] if p["built"] is None]
            faulty = [p for p in r["pairs"] if p["built"] is not None and p["faults"]]
            far = sorted([p for p in r["pairs"] if p.get("offset", 0) > 0.02 * DEVICES[device][1]], key=lambda p: -p["offset"])
            lists = ""
            if missing:
                lists += "<h3>Missing</h3><ul>" + "".join(f"<li>{html.escape(p['text'])} <i>{html.escape(p['board'].get('layer', ''))}</i></li>" for p in missing) + "</ul>"
            if faulty:
                lists += "<h3>Type</h3><ul>" + "".join(f"<li>{html.escape(p['text'])}: {html.escape(', '.join(p['faults']))}</li>" for p in faulty) + "</ul>"
            if far:
                lists += "<h3>Out of place</h3><ul>" + "".join(f"<li>{html.escape(p['text'])}: {p['offset']} px</li>" for p in far[:20]) + "</ul>"
            if r.get("extra"):
                lists += "<h3>Not in the prototype</h3><p class='extra'>" + html.escape(" · ".join(r["extra"][:40])) + "</p>"
            badge = "<span class='ok'>meets the bar</span>" if meets else "<span class='no'>below the bar</span>"
            sections.append(f"<section id='{key}'><h2>{title} {badge}</h2><p>{stats}</p>{imgs}<div class='lists'>{lists}</div></section>")
    page = f"""<!doctype html><meta charset="utf-8"><title>WordPerch prototype parity</title>
<style>
body{{background:#0a0a0b;color:#e8e6e3;font:14px/1.45 Inter,system-ui,sans-serif;margin:32px}}
table{{border-collapse:collapse;margin-bottom:32px}} th,td{{padding:6px 14px;text-align:center;border:1px solid #222}}
th:first-child{{text-align:left}} a{{color:#9cc4ff}} .na{{color:#666}}
section{{border-top:1px solid #222;padding:20px 0}} h2{{font-size:18px;margin:0 0 4px}} h3{{font-size:13px;color:#aaa;margin:12px 0 4px}}
.imgs{{display:flex;gap:12px;align-items:flex-start}} figure{{margin:0;flex:1}} img{{width:100%;border:1px solid #222}}
figcaption{{color:#888;font-size:12px}} .ok{{color:#5c8;font-size:13px}} .no{{color:#e77;font-size:13px}}
.lists{{columns:2;column-gap:32px}} ul{{margin:0;padding-left:18px}} .extra{{color:#9ab}} i{{color:#777}}
</style>
<h1>Prototype parity</h1>
<p>Score out of 100: coverage {int(WEIGHTS['coverage']*100)}%, position {int(WEIGHTS['position']*100)}%, type {int(WEIGHTS['typography']*100)}%, pixels {int(WEIGHTS['pixels']*100)}%.
A screen meets the bar at {int(BAR['score']*100)} with {int(BAR['coverage']*100)}% of the board's text shown.</p>
<table><tr><th></th>{head}</tr>{''.join(summary)}</table>
{''.join(sections)}"""
    path = out / "report.html"
    path.write_text(page)
    return path


def check(scores: dict) -> int:
    if not BASELINE.is_file():
        print(f"No baseline at {BASELINE.relative_to(ROOT)}; run with --update first.", file=sys.stderr)
        return 1
    base = json.loads(BASELINE.read_text())["screens"]
    failures = []
    for name, want in base.items():
        got = scores.get(name)
        if got is None:
            failures.append(f"{name}: no longer rendered")
            continue
        for k, v in want.items():
            # Pixels and the score that includes them are only comparable when both runs had the prototype.
            if k in ("pixels", "score") and ("pixels" not in got) != ("pixels" not in want):
                continue
            if k in got and got[k] < v - TOLERANCE:
                failures.append(f"{name}: {k} {got[k]:.3f}, baseline {v:.3f}")
    for f in failures:
        print("parity regression:", f, file=sys.stderr)
    if not failures:
        print(f"parity holds for {len(base)} screens")
    return 1 if failures else 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="command", required=True)
    m = sub.add_parser("measure")
    m.add_argument("--prototype", type=Path, default=PROTOTYPE)
    c = sub.add_parser("compare")
    c.add_argument("--built", type=Path, default=ROOT / "ui" / "catalog" / "build" / "catalog")
    c.add_argument("--prototype", type=Path, default=PROTOTYPE)
    c.add_argument("--out", type=Path, default=ROOT / "build" / "parity")
    c.add_argument("--check", action="store_true")
    c.add_argument("--update", action="store_true")
    args = parser.parse_args()
    if args.command == "measure":
        measure(args.prototype)
        return 0
    prototype = args.prototype if args.prototype.is_dir() else None
    results = compare(args.built, prototype, args.out)
    scores = rounded(results)
    (args.out / "scores.json").write_text(json.dumps(scores, indent=1) + "\n")
    page = report(results, args.out)
    built = [n for n, r in results.items() if r.get("built")]
    meets = [n for n in built if results[n]["score"] >= BAR["score"] and results[n]["coverage"] >= BAR["coverage"]]
    print(f"{len(meets)} of {len(results)} screens meet the bar ({len(built)} built). Report: {page}")
    for n in sorted(results):
        r = scores[n]
        print(f"  {n:24} " + "  ".join(f"{k[:4]} {r[k]*100:5.1f}" for k in ("score", "coverage", "position", "typography", "pixels") if k in r))
    if args.update:
        BASELINE.parent.mkdir(parents=True, exist_ok=True)
        BASELINE.write_text(json.dumps({"tolerance": TOLERANCE, "bar": BAR, "screens": scores}, indent=1) + "\n")
        print(f"baseline written to {BASELINE.relative_to(ROOT)}")
    return check(scores) if args.check else 0


if __name__ == "__main__":
    sys.exit(main())
