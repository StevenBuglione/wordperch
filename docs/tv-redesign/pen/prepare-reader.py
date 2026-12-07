"""Prepare selected personal EPUBs for the local TV review. Run before snapshot.py."""

import argparse
import json
import re
import ssl
import subprocess
import tempfile
from pathlib import Path
from urllib.request import urlopen
from urllib.parse import urlsplit

HERE = Path(__file__).resolve().parent


def prepare(gateway, ca, ids):
    address = urlsplit(gateway)
    if (
        address.scheme != "https"
        or not address.hostname
        or address.username
        or address.query
        or address.fragment
    ):
        raise ValueError("Use your HTTPS Wordperch gateway")
    context = ssl.create_default_context(cafile=ca)

    def get(path):
        with urlopen(
            gateway.rstrip("/") + "/" + path, context=context, timeout=90
        ) as response:
            return response.read()

    resume = json.loads(get("resume") or b"{}")
    catalog = json.loads(get("library"))
    available = {str(book["id"]) for book in catalog}
    if ids == ["all"]:
        ids = [str(book["id"]) for book in catalog]
    chosen = list(
        dict.fromkeys(ids or ([str(resume["id"])] if resume.get("id") else []))
    )
    if not chosen or any(
        i not in available or not re.fullmatch(r"\d+", i) for i in chosen
    ):
        raise ValueError("Choose an edition from the Kavita catalog")
    with tempfile.TemporaryDirectory(prefix="wordperch-tv-reader-") as tmp:
        for identifier in chosen:
            source = Path(tmp, "book.epub")
            # Match the edition using the original digest provided with the compact reading copy.
            with urlopen(
                gateway.rstrip("/") + "/books/" + identifier + "?format=reader",
                context=context,
                timeout=120,
            ) as r:
                digest = r.headers.get("X-FlowRead-Edition", "")
                if not re.fullmatch("[a-f0-9]{64}", digest):
                    raise ValueError("Missing edition fingerprint")
                source.write_bytes(r.read())

            spec = Path(tmp, "source.json")
            spec.write_text(
                json.dumps(
                    [
                        {
                            "id": identifier,
                            "edition": digest,
                            "file": str(source),
                            "resume": (
                                resume if str(resume.get("id")) == identifier else None
                            ),
                        }
                    ]
                )
            )
            subprocess.run(
                ["node", str(HERE / "prepare-reader.mjs"), str(spec)], check=True
            )
            print("Prepared edition", identifier, flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("gateway")
    parser.add_argument("ids", nargs="*")
    parser.add_argument("--ca")
    args = parser.parse_args()
    prepare(args.gateway, args.ca, args.ids)
