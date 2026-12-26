"""Which build the live-chat lab runs: the server, and the plugins it reviewed, must come from this checkout (#227).

`build` makes the server and leaves a note beside it: the SHA-256 of the program and of every source it was made from.
It works on a builder that has no Git, so the server can be built elsewhere and brought back with its note:

    tools/dev/remote run MACHINE --back target/lab -- tools/dev/intelligence-lab chat build

`of_this_checkout` compares that note with the program and the sources here, and refuses anything else.
"""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[2]
SOURCES = (".cargo", "crates", "plugins", "Cargo.lock", "Cargo.toml", "CHANGELOG.md", "VERSION", "rust-toolchain.toml")
BUILT = ("wordperch", "wordperch-content-helper")
NOTE = "wordperch.built.json"
LEFTOVERS = {"target", "__pycache__", "node_modules"}


class Old(Exception):
    """This isn't a build of this checkout."""


def sha256(file):
    with open(file, "rb") as data:
        return hashlib.file_digest(data, "sha256").hexdigest()


def git(root, *words):
    """What Git answers here. None where this folder isn't a checkout of its own, as on a builder."""
    if not (Path(root) / ".git").exists():
        return None
    done = subprocess.run(["git", "-C", str(root), *words], capture_output=True)
    return done.stdout if done.returncode == 0 else None


def files(root, within):
    """The files Git has or would add. All of them where there is no Git, as on a builder."""
    listed = git(root, "ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", *within)
    if listed is not None:
        found = {root / os.fsdecode(name) for name in listed.split(b"\0") if name}
    else:
        tops = [root / name for name in within]
        found = {top for top in tops if top.is_file()}
        for top in tops:
            for folder, folders, names in os.walk(top):
                folders[:] = [name for name in folders if name not in LEFTOVERS]
                found |= {Path(folder) / name for name in [*folders, *names]}
    return sorted(file for file in found if file.is_symlink() or file.is_file())


def digest(root, within):
    """One SHA-256 for these files' names and bytes. A link counts as where it points."""
    whole = hashlib.sha256()
    for file in files(root, within):
        content = hashlib.sha256(os.fsencode(os.readlink(file))).hexdigest() if file.is_symlink() else sha256(file)
        whole.update(f"{file.relative_to(root)}\0{content}\n".encode())
    return whole.hexdigest()


def uncovered(root, dependencies):
    """The files the compiler read inside the checkout that `digest` wouldn't notice a change in."""
    read = [Path(name) for name in dependencies.split(": ", 1)[-1].replace("\\ ", "\0").split()]
    inside = [file.relative_to(root) for file in read if file.is_relative_to(root)]
    return sorted(str(file) for file in inside if file.parts[0] not in {*SOURCES, "target"})


def build(out=None, root=ROOT):
    out = Path(out or root / "target/lab")
    before = digest(root, SOURCES)
    subprocess.run([root / "tools/dev/cargo", "build", "--release", "-p", "wordperch-server", "-p", "wordperch-content-helper"],
                   cwd=root, check=True)
    made = Path(os.environ.get("CARGO_TARGET_DIR") or root / "target") / "release"
    if missed := uncovered(root, (made / "wordperch.d").read_text()):
        raise Old(f"The server is also made from {missed[0]}. Add it to SOURCES in {Path(__file__).name}")
    if digest(root, SOURCES) != before:
        raise Old("The sources changed while the server was built. Build it again")
    out.mkdir(parents=True, exist_ok=True)
    (out / NOTE).unlink(missing_ok=True)
    for name in BUILT:
        shutil.copy2(made / name, out / f"{name}.part")
        (out / f"{name}.part").replace(out / name)
    (out / NOTE).write_text(json.dumps({"program": sha256(out / "wordperch"), "sources": before}) + "\n")
    return out / "wordperch"


def of_this_checkout(program, root=ROOT, git_needed=True):
    """What this server is, or `Old` with the reason it can't stand for this checkout."""
    how = "Build it with tools/dev/intelligence-lab chat build"
    revision = (git(root, "rev-parse", "HEAD") or b"").decode().strip() or None
    if git_needed and not revision:
        raise Old("This isn't a Git checkout, so no result could name its revision")
    changed = revision and git(root, "status", "--porcelain") != b""
    if changed and git_needed:
        raise Old("This checkout has changes that aren't committed, so no revision names it. Commit them first")
    note = Path(program).with_name(NOTE)
    if not note.is_file():
        raise Old(f"Nothing says what {program} was built from. {how}")
    said = json.loads(note.read_text())
    if said["program"] != sha256(program):
        raise Old(f"{program} was replaced after it was built. {how}")
    if said["sources"] != digest(root, SOURCES):
        raise Old(f"{program} was built from other sources than this checkout's. {how}")
    return {"revision": None if changed else revision, "server": said["program"], "sources": said["sources"]}
