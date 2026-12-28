"""Refuse a push whose commits carry another address than their author's earlier commits.

Someone whose commits on origin/main use an address that receives no mail wants it that way, and a new clone falls back
to whatever address the computer knows. What is already on origin/main is the only source, so no address is written here,
and none is printed. Who has no commits there yet isn't affected.
"""
import re
import subprocess
import sys

MAIN = "refs/remotes/origin/main"
SILENT = re.compile(r"(^|[@.+_-])no-?reply([@.+_-]|$)")


def git(*args):
    return subprocess.check_output(["git", *args], text=True, errors="replace", stderr=subprocess.DEVNULL).strip()


def people(*revisions):
    """Each commit with the name and address of its author and of who committed it."""
    lines = git("log", "--no-show-signature", "--format=%H%x00%an%x00%ae%x00%cn%x00%ce", *revisions, "--").splitlines()
    for line in lines:
        commit, author, wrote, committer, committed = line.split("\0")
        yield commit, {(author.strip().casefold(), wrote.casefold()), (committer.strip().casefold(), committed.casefold())}


def known():
    """The addresses of each name on origin/main, the newest first."""
    found = {}
    if subprocess.run(["git", "rev-parse", "--verify", "--quiet", MAIN], stdout=subprocess.DEVNULL).returncode == 0:
        for _, pairs in people(MAIN):
            for name, address in sorted(pairs):
                found.setdefault(name, {})[address] = None
    return {name: list(addresses) for name, addresses in found.items()}


def usual(name):
    """The address without mail that this person's commits on origin/main use, or None."""
    return next(filter(SILENT.search, known().get((name or "").strip().casefold(), [])), None)


def is_other(name, address, earlier):
    before = earlier.get(name, [])
    return any(map(SILENT.search, before)) and address not in before and not SILENT.search(address)


def outgoing(lines, earlier):
    seen = set()
    for line in lines:
        _, tip, _, old = line.split()
        if not tip.strip("0"):
            continue
        # A commit that is already on another branch of the server counts too: this push would spread it.
        revisions = [tip, "^" + MAIN, *(["^" + old] if old.strip("0") else [])]
        for commit, pairs in people(*revisions):
            if commit not in seen and any(is_other(name, address, earlier) for name, address in pairs):
                seen.add(commit)
                yield commit[:12]


def main():
    try:
        earlier = known()
        refused = list(outgoing(sys.stdin, earlier)) if earlier else []
    except subprocess.CalledProcessError:
        print("Cannot inspect the outgoing history. Fetch the remote branch and retry.", file=sys.stderr)
        return 1
    if not refused:
        return 0
    shown = ", ".join(refused[:10]) + (f" and {len(refused) - 10} more" if len(refused) > 10 else "")
    print(f"These commits use another address than your earlier commits: {shown}", file=sys.stderr)
    print("Nothing was pushed. See docs/contributing/releases.md#the-address-in-your-commits for how to correct them.",
          file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main())
