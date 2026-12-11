"""Install component goldens exported from Pencil and write design/kit/manifest.json.

Pencil exports each variant as <variantId>.png with a transparent background. Kit components
take their mode from the screen, so this script flattens each image onto the dark canvas
(color.canvas, #0A0A0B), the background the Compose golden tests draw on. Then it files the
image under goldens/components/<Compose name>/<axis=value-...>.png.

Usage: python3 -I design/pencil/scripts/goldens.py <directory of exported PNGs>
Needs ImageMagick (`magick`).
"""
import hashlib, json, pathlib, subprocess, sys

KIT = pathlib.Path(__file__).resolve().parents[2] / "kit"
CANVAS = "#0A0A0B"


def sha(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()


def main(src):
    comps = json.loads((KIT / "components.json").read_text())
    goldens, missing = {}, []
    for c in comps["components"]:
        for v in c["variants"]:
            png = src / f"{v['id']}.png"
            if not png.exists():
                missing.append(f"{c['compose']} {v['name']} ({v['id']})")
                continue
            rel = f"goldens/components/{c['compose']}/" + "-".join(f"{k}={x}" for k, x in v["variant"].items()) + ".png"
            out = KIT / rel
            out.parent.mkdir(parents=True, exist_ok=True)
            subprocess.run(["magick", str(png), "-background", CANVAS, "-flatten", "-strip", str(out)], check=True)
            goldens[rel] = sha(out)
    manifest = {
        "kit": comps["kit"],
        "source": comps["file"],
        "page": comps["page"],
        "background": CANVAS,
        "scripts": ["design/pencil/scripts/export-tokens.js", "design/pencil/scripts/kit-lint.js",
                    "design/pencil/scripts/tokens.py", "design/pencil/scripts/goldens.py"],
        "files": {k: sha(KIT / k) for k in ("pencil-variables.json", "tokens.json", "components.json")},
        "goldens": dict(sorted(goldens.items())),
    }
    (KIT / "manifest.json").write_text(json.dumps(manifest, indent=1) + "\n")
    print(f"{len(goldens)} goldens")
    if missing:
        print("missing:\n  " + "\n  ".join(missing))
        sys.exit(1)


main(pathlib.Path(sys.argv[1]))
