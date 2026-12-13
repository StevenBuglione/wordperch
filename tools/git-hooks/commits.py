"""Check the same Conventional Commit subject at authoring time and before a push."""
import json
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
SUBJECT = re.compile(
    r"(?:build|chore|ci|docs|feat|fix|perf|refactor|revert|style|test)"
    r"(?:\([a-zA-Z0-9][a-zA-Z0-9_./-]*\))?!?: \S.*"
)


def git(*args):
    return subprocess.check_output(["git", *args], text=True, errors="replace").strip()


def valid(message, *, merge=False):
    subject = message.partition("\n")[0].rstrip()
    return bool(SUBJECT.fullmatch(subject)) or (merge and subject.startswith("Merge "))


def outgoing(lines):
    # Exempt only the history predating the release policy, even for a new branch.
    config = json.loads((ROOT / ".github/release-please-config.json").read_text())
    base = config["bootstrap-sha"]
    excluded = []
    if subprocess.run(["git", "cat-file", "-e", base + "^{commit}"],
                      stderr=subprocess.DEVNULL).returncode == 0:
        excluded.append("^" + base)
    seen = set()
    for line in lines:
        _, tip, ref, old = line.split()
        if not ref.startswith("refs/heads/") or not tip.strip("0"):
            continue
        revisions = [tip, *excluded]
        if old.strip("0"):
            revisions.append("^" + old)
        # Read a whole range in one process. NUL separates fields even for multiline bodies.
        log = git("log", "--no-show-signature", "-z", "--format=%H%x00%P%x00%B", *revisions, "--")
        fields = iter(log.split("\0"))
        for sha, parents, message in zip(fields, fields, fields):
            if sha in seen:
                continue
            seen.add(sha)
            if not valid(message, merge=len(parents.split()) > 1):
                yield sha[:12]


def main():
    if sys.argv[1] == "message":
        message = Path(sys.argv[2]).read_text(errors="replace")
        if valid(message, merge=Path(git("rev-parse", "--git-path", "MERGE_HEAD")).exists()):
            return 0
    elif sys.argv[1] == "push":
        try:
            invalid = list(outgoing(sys.stdin))
        except subprocess.CalledProcessError:
            print("Cannot inspect the outgoing history. Fetch the remote branch and retry.", file=sys.stderr)
            return 1
        if not invalid:
            return 0
        print("Invalid outgoing commits:", ", ".join(invalid), file=sys.stderr)
    else:
        raise SystemExit("Expected message FILE or push")
    print('Use a Conventional Commit like "fix(reader): restore the last page".', file=sys.stderr)
    print("See docs/contributing/releases.md for types, scopes and breaking changes.", file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main())
