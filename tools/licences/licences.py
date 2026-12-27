#!/usr/bin/env python3
"""Collect the licence notices of everything a bundle ships, and refuse a bundle that lacks one (#347).

    licences.py crates --title TEXT --tree FILE --metadata FILE OUT   # the Rust crates that `cargo tree` lists
    licences.py libraries --packages FILE --folder FOLDER OUT         # pdfium and the libraries beside it
    licences.py sources --packages FILE --version VERSION OUT         # where the copyleft parts' source is
    licences.py reader STAGE                                          # every package in the web reader has a licence
    licences.py web READER                                            # every file of a built web reader has a rule
    licences.py check TREE                                            # every file of a bundle has its notices
    licences.py ready                                                 # whether the notices may be published
    licences.py archive --version VERSION [--draft] FOLDER OUT        # the source archive that SOURCES.txt promises

parts.toml says which library each file belongs to and which notices cover each path. texts/ holds the texts that the
packages themselves don't bring along. docs/v2.0/platform/server-manager.md explains how to update both.
"""
import argparse
from fnmatch import fnmatchcase
from functools import cache
import io
import json
from pathlib import Path
import re
import sys
import tarfile
import tomllib
from urllib.parse import unquote, urlparse

HERE = Path(__file__).resolve().parent
RULE = "=" * 100
NAMED = re.compile(r"(licen[cs]e|copying|copyright|notice|patents|unlicense)", re.I)
CODE = {".rs", ".go", ".c", ".h", ".cc", ".cpp", ".py", ".json", ".toml"}
# Licences whose text names nobody, so the standard text is the whole notice.
STANDARD = {
    "Apache-2.0": ["Apache-2.0"],
    "Apache-2.0 WITH LLVM-exception": ["Apache-2.0", "LLVM-exception"],
    "MPL-2.0": ["MPL-2.0"],
}
# Texts that several libraries share, printed once.
SHARED = {"LGPL-2.1", "GPL-3", "GCC-exception-3.1"}
# What tools/release/bundle takes out of the web reader before it packs.
LEFT_OUT = ("*.symbols", "wimp.*", "*.js.map")
MIRRORS = {"mirror://gnome/": "https://download.gnome.org/"}


class Missing(Exception):
    """A part without its notice."""


def parts():
    return tomllib.loads((HERE / "parts.toml").read_text())


def text(name):
    return (HERE / "texts" / f"{name}.txt").read_text().strip()


def notices(folder):
    """The licence files of a crate: its own, then those of code it carries in folders."""
    found = [file for file in folder.rglob("*") if NAMED.match(file.name) and file.suffix.lower() not in CODE and file.is_file()]
    own = [file for file in found if file.parent == folder]
    return own, [file for file in found if file.parent != folder]


def standard(expression):
    for choice in re.split(r"\s+OR\s+|/", expression or ""):
        if names := STANDARD.get(choice.strip(" ()")):
            return [text(name) for name in names]
    return []


def crates(title, tree, metadata, borrowed):
    known = {(one["name"], one["version"]): one for one in json.loads(metadata)["packages"]}
    index, texts = [], {}
    for name, version in sorted({tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}):
        one = known[name, version.removeprefix("v")]
        if one["source"] is None:
            continue
        heading = f"{name} {one['version']}"
        folder = Path(one["manifest_path"]).parent
        own, carried = notices(folder)
        whole = [file.read_text(errors="replace").strip() for file in own]
        if not whole and name in borrowed:
            siblings = [other for other in known.values() if other["name"] == borrowed[name] and other["repository"] == one["repository"]]
            whole = [file.read_text(errors="replace").strip() for other in siblings
                     for file in notices(Path(other["manifest_path"]).parent)[0]]
        whole = [each for each in dict.fromkeys(whole) if each] or standard(one["license"])
        if not whole:
            raise Missing(f"{heading} ({one['license']}) comes without a licence text")
        whole += [file.read_text(errors="replace").strip() for file in carried]
        index.append(f"{heading} - {one['license'] or 'its own licence'} - https://crates.io/crates/{name}/{one['version']}"
                     + (f" - by {', '.join(re.sub(r' *<.*?>', '', who) for who in one['authors'])}" if one["authors"] else ""))
        for each in filter(None, whole):
            texts.setdefault(each, []).append(heading)
    if not index:
        raise Missing("cargo listed no crates")
    lines = [title, "", "Each address has the crate's source.", "", *index]
    for each, owners in texts.items():
        lines += ["", RULE, *dict.fromkeys(owners), "", each]
    return "\n".join(lines) + "\n"


def libraries(packages, folder):
    table, shipped = parts()["library"], {file.name for file in folder.iterdir()}
    lines = ["The PDF engine and the libraries it needs, with their licences. SOURCES.txt says where their source is.",
             "The GNU licences they share are at the end."]
    claimed, shared = set(), {}
    for name, one in table.items():
        actual = packages[one.get("package", name)]["version"]
        if actual != one["version"]:
            raise Missing(f"{name} is now {actual}. Read its licence, then update its text and version in tools/licences")
        files = sorted(file for file in shipped if any(fnmatchcase(file, pattern) for pattern in one["files"]))
        if not files:
            raise Missing(f"no file of {name} is in the bundle. Remove it from tools/licences/parts.toml")
        claimed.update(files)
        lines += ["", RULE, f"{name} {one['version']} - {one['licence']}", *(f"file: {file}" for file in files)]
        for each in one["texts"]:
            if each in SHARED:
                shared.setdefault(each, []).append(name)
            else:
                lines += ["", text(each)]
    for each, owners in shared.items():
        lines += ["", RULE, f"{each}, for {', '.join(owners)}", "", text(each)]
    if unknown := sorted(shipped - claimed):
        raise Missing(f"no licence is recorded for {', '.join(unknown)}")
    return "\n".join(lines) + "\n"


def sources(packages, version):
    revision = packages["nixpkgs"]
    lines = [
        "Some parts of this bundle are under licences that also give you their source: the LGPL, the GPL with the GCC",
        "exception, and the MPL. The exact source of each is named here, with the changes that were made to it.",
        "",
        f"Wherever this bundle is offered, wordperch-{version}-sources.tar is offered beside it with the same source.",
        "",
        "lib/pdfium holds these libraries as ordinary shared files. You may replace any of them with your own build.",
    ]
    for name, one in parts()["library"].items():
        if not one.get("source"):
            continue
        actual = packages[one.get("package", name)]
        if not actual["urls"] or not actual["hash"]:
            raise Missing(f"where the source of {name} is isn't known")
        urls = actual["urls"]
        for short, address in MIRRORS.items():
            urls = [url.replace(short, address) for url in urls]
        if any(not url.startswith("https://") for url in urls):
            raise Missing(f"the source of {name} needs an address people can open, not {urls}")
        lines += ["", f"{name} {actual['version']} - {one['licence']}", *(f"  {url}" for url in urls), f"  {actual['hash']}"]
        lines += [f"  changed by https://github.com/NixOS/nixpkgs/blob/{revision}/{patch}" for patch in actual["patches"]]
        lines += [f"  built as https://github.com/NixOS/nixpkgs/tree/{revision} describes"]
    lines += ["", "Rust crates under the MPL are unchanged. rust-programs.txt and rust-plugins.txt give the address of each.",
              "The certificate list is Mozilla's, under the MPL. certificates.txt gives its address.",
              "The web reader's text editor, AppFlowy Editor, is used under the MPL. Its source is",
              "https://github.com/AppFlowy-IO/appflowy-editor, and apps/flutter/tool/web_editor.py in WordPerch's own source",
              "holds the changes: https://github.com/StevenBuglione/wordperch"]
    return "\n".join(lines) + "\n"


def reader(stage):
    """Flutter leaves a package without a licence out of the reader's NOTICES and says nothing."""
    config = stage / ".dart_tool/package_config.json"
    listed = json.loads(config.read_text())
    sdk = unquote(urlparse(listed["flutterRoot"]).path)
    for one in listed["packages"]:
        root = Path(unquote(urlparse(one["rootUri"]).path))
        root = root if root.is_absolute() else (config.parent / root).resolve()
        if root == stage.resolve() or root.is_relative_to(sdk):
            continue
        if not (root / "LICENSE").is_file() or not (root / "LICENSE").read_text(errors="replace").strip():
            raise Missing(f"the Flutter package {one['name']} comes without a licence")


@cache
def held(tree, notice):
    """The text that a pattern finds, or nothing."""
    return "\n".join(one.read_text(errors="replace").strip() for one in sorted(tree.glob(notice)) if one.is_file())


def rule_of(path, rules):
    return next((rule for rule in rules if any(fnmatchcase(path, pattern) for pattern in rule["files"])), None)


def refuse(problems):
    if problems:
        raise Missing("\n".join(problems[:20] + ([f"and {len(problems) - 20} more"] if len(problems) > 20 else [])))


def web(folder):
    """The same question as check's, asked as soon as the web reader is built instead of when a bundle is."""
    rules = parts()["notices"]
    paths = [f"web/{file.relative_to(folder).as_posix()}" for file in sorted(folder.rglob("*")) if file.is_file()]
    refuse([f"{path} is in no part of tools/licences/parts.toml" for path in paths
            if not any(fnmatchcase(path, f"*/{name}") for name in LEFT_OUT) and rule_of(path, rules) is None])


def check(tree):
    rules = parts()["notices"]
    problems = []
    for file in sorted(file for file in tree.rglob("*") if file.is_file()):
        path = file.relative_to(tree).as_posix()
        rule = rule_of(path, rules)
        if rule is None:
            problems.append(f"{path} is in no part of tools/licences/parts.toml")
            continue
        for notice in rule["by"]:
            words = held(tree, notice)
            if not words.strip():
                problems.append(f"{path} needs {notice}")
            elif rule.get("named") and f"\nfile: {file.name}\n" not in words:
                problems.append(f"{notice} doesn't name {path}")
    refuse(problems)


def unsettled():
    """What has to be put right before anything is published. A bundle for ourselves may be made without it."""
    found = [f"the licence text of {name} is from {one['read']}, and the bundle has {one['version']}"
             for name, one in parts()["library"].items() if one.get("read", one["version"]) != one["version"]]
    for followed in text("followed").split(RULE)[1:]:
        title = followed.strip().splitlines()[0]
        if " - http" in title and not re.search(r"^\s*Copyright\b.*\d{4}", followed, re.M):
            found.append(f"{title.partition(' - ')[0]} has no copyright line in tools/licences/texts/followed.txt")
    return found


def ready():
    if problems := unsettled():
        raise Missing("this can't be published yet:\n" + "\n".join(problems))


def archive(folder, version, out, draft=False):
    if not draft:
        ready()
    wanted = {name for name, one in parts()["library"].items() if one.get("source")}
    there = {file.name for file in folder.iterdir()}
    if wanted != there:
        raise Missing(f"the archive needs the source of {', '.join(sorted(wanted))}, not {', '.join(sorted(there)) or 'nothing'}")
    for name in sorted(wanted):
        if not any(file.is_file() and file.stat().st_size for file in (folder / name).iterdir()):
            raise Missing(f"the source of {name} is missing or empty")
    top = f"wordperch-{version}-sources"
    with tarfile.open(out, "w", format=tarfile.PAX_FORMAT) as packed:
        for file in sorted(file for file in folder.rglob("*") if file.is_file()):
            words = file.read_bytes()
            entry = tarfile.TarInfo(f"{top}/{file.relative_to(folder).as_posix()}")
            entry.size, entry.mode = len(words), 0o644
            packed.addfile(entry, io.BytesIO(words))


def main(arguments):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    for name, options in {"crates": ("title", "tree", "metadata"), "libraries": ("packages", "folder"),
                          "sources": ("packages", "version")}.items():
        command = commands.add_parser(name)
        for option in options:
            command.add_argument(f"--{option}", required=True)
        command.add_argument("out", type=Path)
    commands.add_parser("reader").add_argument("stage", type=Path)
    commands.add_parser("web").add_argument("reader", type=Path)
    commands.add_parser("check").add_argument("tree", type=Path)
    commands.add_parser("ready")
    packing = commands.add_parser("archive")
    packing.add_argument("--version", required=True)
    packing.add_argument("--draft", action="store_true")
    packing.add_argument("folder", type=Path)
    packing.add_argument("out", type=Path)
    asked = parser.parse_args(arguments)
    if asked.command == "reader":
        reader(asked.stage)
    elif asked.command == "web":
        web(asked.reader)
    elif asked.command == "check":
        check(asked.tree)
    elif asked.command == "ready":
        ready()
    elif asked.command == "archive":
        archive(asked.folder, asked.version, asked.out, asked.draft)
    elif asked.command == "crates":
        borrowed = parts()["crate"]
        asked.out.write_text(crates(asked.title, Path(asked.tree).read_text(), Path(asked.metadata).read_text(), borrowed))
    else:
        packages = json.loads(Path(asked.packages).read_text())
        asked.out.write_text(libraries(packages, Path(asked.folder)) if asked.command == "libraries" else sources(packages, asked.version))


if __name__ == "__main__":
    try:
        main(sys.argv[1:])
    except Missing as missing:
        sys.exit(f"licences: {missing}")
