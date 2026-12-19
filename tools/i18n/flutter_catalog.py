#!/usr/bin/env python3
"""Compile the shared interface catalogs for Flutter. No runtime English-text lookup."""
import argparse
from collections import defaultdict
import json
from pathlib import Path
import re
import runpy
import xml.etree.ElementTree as xml

ROOT = Path(__file__).resolve().parents[2]
READER = ROOT / "apps/flutter/lib/reader"
TARGET = READER / "i18n/messages.g.dart"
FORMAT = re.compile(r"%(\d+)\$[ds]")
LANGUAGES = ("values", "values-es", "values-en-rXA")


def name(key):
    return re.sub(r"_([a-z])", lambda m: m[1].upper(), key)


def strings():
    entries = defaultdict(dict)
    for module in ("kit", "screens"):
        root = ROOT / "apps/flutter/i18n" / module
        for lang in LANGUAGES:
            for path in sorted((root / lang).glob("*.xml")):
                for node in xml.parse(path).getroot():
                    key = name(node.attrib["name"])
                    if lang in entries[key]:
                        raise ValueError(f"Duplicate interface key {key}")
                    if node.tag == "string":
                        value = node.text or ""
                    elif node.tag == "plurals":
                        value = {item.attrib["quantity"]: item.text or "" for item in node}
                    elif node.tag == "string-array":
                        value = [item.text or "" for item in node]
                    else:
                        raise ValueError(node.tag)
                    entries[key][lang] = value
    # Flutter-specific wording without an equivalent entry in the shared catalogs.
    pseudo = runpy.run_path(str(ROOT / "tools/i18n/catalog"))["pseudo"]
    extra = json.loads((ROOT / "apps/flutter/l10n/reader.json").read_text())
    for key, value in extra.items():
        if key in entries or set(value) != {"en", "es"} or not all(value.values()):
            raise ValueError(f"Invalid Flutter string {key}")
        entries[key] = dict(zip(LANGUAGES, (value["en"], value["es"], pseudo(value["en"]))))
    return entries


def quote(value):
    literal = json.dumps(value.replace("\\n", "\n"), ensure_ascii=False).replace("$", "\\$")
    def interpolate(match):
        name = "v" + match[1]
        if re.match(r"[a-zA-Z_0-9$]", literal[match.end():]):
            return "${" + name + "}"
        return "$" + name

    return re.sub(r"%(\d+)\\\$[ds]", interpolate, literal)


def text(value):
    if isinstance(value, dict):
        return f"(count == 1 ? {quote(value['one'])} : {quote(value['other'])})"
    if isinstance(value, list):
        return "const <String>[" + ", ".join(map(quote, value)) + "]"
    return quote(value)


def compile_messages():
    lines = [
        "part of 'language.dart';",
        "",
        "class ReaderStrings {",
        "  const ReaderStrings(this._language);",
        "  final String _language;",
    ]
    for key, entry in sorted(strings().items()):
        source = entry["values"]
        args = ["int count"] if isinstance(source, dict) else []
        count = max(map(int, FORMAT.findall(str(source))), default=0)
        args.extend(f"Object? v{i}" for i in range(1, count + 1))
        label = key + "(" + ", ".join(args) + ")" if args else "get " + key
        kind = "List<String>" if isinstance(source, list) else "String"
        en, es, pseudo = (text(entry.get(lang, source)) for lang in LANGUAGES)
        lines.append(f"  {kind} {label} => _language == 'es' ? {es} : "
                     f"kDebugMode && _language == 'en-XA' ? {pseudo} : {en};")
    lines.append("}")
    return "\n".join(lines) + "\n"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    generated = compile_messages()
    if args.check:
        if TARGET.read_text() != generated:
            raise SystemExit("Update Flutter interface strings with python3 tools/i18n/flutter_catalog.py")
    else:
        TARGET.parent.mkdir(exist_ok=True)
        TARGET.write_text(generated)
