"""Retired operations (M10 S5h, D4) and the clients that can no longer update.

M10 removes 13 operations from the contract and the server: the local model (#271), the voice-bookmark lab and
presenting on a display. Installed clients don't update themselves, so each retirement must be one they never call.
Preview builds (203 and later) are made only from commits already on origin/main (tools/release/preview), so every
revision of `apps/flutter/lib` in this history is checked.

The one exception is Admin → AI's local model status (`localProviderStatus`), which frozen builds ask for in an
`OwnerSection`. The server now answers a bare 404 there, and the section shows its error with a retry
(`owner_test.dart`, "a retired route shows the section error"). This file checks that every frozen revision asks for
it only there, with that error handling. The voice-bookmark calls lived only in the separate voice-lab entry point,
which no reader build imports.

    python3 -m unittest discover -s tests/integration -p test_frozen_clients.py

It reads git history only (no build, server or network), so it needs a clone with history.
"""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import json
from pathlib import Path
import re
import subprocess
import unittest

ROOT = Path(__file__).resolve().parents[2]
RETIRED = {
    "localProviderStatus": ("GET", "/api/v2/reader/local-provider"),
    "queueStudyJob": ("POST", "/api/v2/editions/{edition}/study-jobs"),
    "createLocalStudyPrompt": ("POST", "/api/v2/editions/{edition}/study-prompt"),
    **{f"{action}VoiceBookmark": ("POST", f"/api/v2/books/{{id}}/intelligence/bookmark/{action}")
       for action in ("prepare", "commit", "receipt", "cancel", "undo")},
    "postDisplaysIdPresentation": ("POST", "/api/v2/displays/{id}/presentation"),
    "deleteDisplaysIdPresentation": ("DELETE", "/api/v2/displays/{id}/presentation"),
    "postDisplaysIdPresentationSaveDraft": ("POST", "/api/v2/displays/{id}/presentation/save-draft"),
    "postDisplaysIdPresentationUndo": ("POST", "/api/v2/displays/{id}/presentation/undo"),
}
# The retired paths as clients spell them (a GET of `study-jobs` stays, so that path isn't one).
PATHS = r"reader/local-provider|/study-prompt|intelligence/bookmark|/presentation\b"
FLUTTER = "apps/flutter/lib"
VOICE_LAB = (f"{FLUTTER}/voice_lab/", f"{FLUTTER}/voice_lab_main.dart")
ADMIN = f"{FLUTTER}/reader/admin/metadata.dart"
SECTION = f"{FLUTTER}/reader/admin/common.dart"


def git(*args, check=True):
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, check=check).stdout


def grep(revision, pattern, *paths):
    """`path:line:text` for each match at `revision` (None: the working tree), without the revision prefix."""
    found = subprocess.run(["git", "grep", "-n", "-E", pattern, *([revision] if revision else []), "--", *paths],
                           cwd=ROOT, capture_output=True, text=True)
    assert found.returncode in (0, 1), found.stderr
    return [line.removeprefix(f"{revision}:") for line in found.stdout.splitlines()]


def written(path):
    """Whether people wrote it: generated `*.g.dart` files define every operation, which calls none of them."""
    return not path.endswith(".g.dart")


def history():
    """Every revision of the Flutter sources reachable from HEAD."""
    return git("rev-list", "HEAD", "--", FLUTTER).split()


def sources():
    """Each text a Flutter source ever had, as {(path, blob)}: whatever some revision holds, some commit put there. A
    revision differs from its parents in a few files, so this reads each text once instead of once a revision."""
    changes = git("log", "--full-history", "-m", "--root", "--raw", "--no-abbrev", "--no-renames", "--format=", "HEAD",
                  "--", FLUTTER)
    found = set()
    for line in changes.splitlines():
        facts, path = line.split("\t", 1)
        _, mode, _, blob, _ = facts.split()
        if mode != "000000":
            found.add((path, blob))
    return found


def objects(names):
    """The blob and text of each object, in order: (None, None) for one that doesn't exist."""
    with subprocess.Popen(["git", "cat-file", "--batch"], cwd=ROOT, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as reader:
        for name in names:
            reader.stdin.write(name.encode() + b"\n")
            reader.stdin.flush()
            head = reader.stdout.readline().split()
            if head[-1] == b"missing":
                yield None, None
                continue
            body = reader.stdout.read(int(head[2]) + 1)[:-1]
            yield head[0].decode(), body.decode(errors="replace")


def matches(text, pattern):
    return [line for line in text.splitlines() if pattern.search(line)]


class FrozenClients(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if git("rev-parse", "--is-shallow-repository").strip() != "false":
            raise unittest.SkipTest("needs a clone with history (this one is shallow)")

    def test_the_contract_offers_none_of_them(self):
        contract = json.loads((ROOT / "contracts/v2/setup.openapi.json").read_text())
        offered = {op["operationId"]: (method.upper(), path) for path, item in contract["paths"].items()
                   for method, op in item.items() if isinstance(op, dict) and "operationId" in op}
        self.assertEqual(set(), set(RETIRED) & set(offered))
        self.assertEqual(set(), set(RETIRED.values()) & set(offered.values()))
        self.assertNotIn("local_ollama", json.dumps(contract))

    def test_frozen_flutter_builds_call_only_the_local_model_status(self):
        names = "|".join(RETIRED)
        # `Operation.x` through `Api`, or `.x(` through the typed `ApiCalls`.
        uses, paths, lab = (re.compile(rule) for rule in (rf"Operation\.({names})\b|\.({names})\(", PATHS, "voice_lab"))
        revisions = history()
        self.assertGreater(len(revisions), 1)
        held = sorted(pair for pair in sources() if not pair[0].startswith(VOICE_LAB))
        self.assertGreater(len(held), len(git("ls-files", "--", FLUTTER).splitlines()) - 1)
        calling = set()
        for (path, blob), (_, text) in zip(held, objects(blob for _, blob in held), strict=True):
            with self.subTest(path=path, blob=blob[:8]):
                # No reader, TV or native entry point reaches the voice lab.
                self.assertEqual([], matches(text, lab))
                if not written(path):
                    continue
                self.assertEqual([], matches(text, paths))
                calls = matches(text, uses)
                if path == ADMIN and calls:
                    calling.add(blob)
                    calls = [line for line in calls if "OwnerSection(api, Operation.localProviderStatus," not in line]
                self.assertEqual([], calls)
        self.assertTrue(calling, "the history no longer holds the call this test is about")
        asked = [f"{revision}:{path}" for revision in revisions for path in (ADMIN, SECTION)]
        found = list(objects(asked))
        sections = {section: revision for revision, (admin, _), section in zip(revisions, found[::2], found[1::2], strict=True)
                    if admin in calling}
        for (_, source), revision in sections.items():
            with self.subTest(revision=revision[:8]):
                self.section_shows_its_error(source)

    def section_shows_its_error(self, source):
        """The frozen `OwnerSection` catches any failure and shows it with a retry instead of its content."""
        reload = source[source.index("Future<void> reload() async {"):source.index("Future<bool> change(")]
        self.assertRegex(reload, r"catch \(e\) \{\s+if \(mounted && turn == _request\) \{\s+setState\(\(\) \{\s+"
                                 r"failure = humanError\(e\);")
        self.assertRegex(source, re.escape("? const Center(child: CircularProgressIndicator.adaptive())\n"
                                           "          : Notice(failure!, retry: reload);"))

    def test_this_build_calls_none_of_them(self):
        # Generated code included: `cargo xtask dart` no longer emits them.
        self.assertEqual([], grep(None, r"\b(" + "|".join(RETIRED) + r")\b", FLUTTER, "apps/flutter/test"))
        self.assertEqual([], grep(None, PATHS, FLUTTER))
        self.assertFalse((ROOT / VOICE_LAB[1]).exists())


if __name__ == "__main__":
    unittest.main()
