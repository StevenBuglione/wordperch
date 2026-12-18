"""Retired operations (M10 S5h, D4) and the clients that can no longer update.

M10 removes 13 operations from the contract and both servers: the local model (#271), the voice-bookmark lab and
presenting on a display. Installed clients don't update themselves, so each retirement must be one they never call:

- the archived Kotlin clients, at the shipping revision `flutter_shipping.SHIPPING`;
- every Flutter build since the clients moved to Flutter. Preview builds (203 and later) are made only from commits
  already on origin/main (tools/release/preview), so every revision of `apps/flutter/lib` in this history is checked.

The one exception is Admin → AI's local model status (`localProviderStatus`), which frozen Flutter builds ask for in
an `OwnerSection`. Both servers now answer Ktor's bare 404 there, and the section shows its error with a retry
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

sys.path.insert(0, str(Path(__file__).resolve().parent))
from flutter_shipping import SHIPPING  # noqa: E402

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


def written(lines):
    """Hand-written lines: generated `*.g.dart` files define every operation, which calls none of them."""
    return [line for line in lines if not line.split(":", 1)[0].endswith(".g.dart")]


def shipped(lines):
    """Lines outside the Kotlin client's tests, which no app ships."""
    return [line for line in lines if "/src/commonTest/" not in line.split(":", 1)[0]]


def history():
    """Every revision of the Flutter sources reachable from HEAD."""
    return git("rev-list", "HEAD", "--", FLUTTER).split()


class FrozenClients(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if subprocess.run(["git", "cat-file", "-e", SHIPPING + "^{commit}"], cwd=ROOT,
                          capture_output=True).returncode:
            raise unittest.SkipTest("needs a clone with history (the shipping revision is missing)")

    def test_the_contract_offers_none_of_them(self):
        contract = json.loads((ROOT / "contracts/v2/setup.openapi.json").read_text())
        offered = {op["operationId"]: (method.upper(), path) for path, item in contract["paths"].items()
                   for method, op in item.items() if isinstance(op, dict) and "operationId" in op}
        self.assertEqual(set(), set(RETIRED) & set(offered))
        self.assertEqual(set(), set(RETIRED.values()) & set(offered.values()))
        self.assertNotIn("local_ollama", json.dumps(contract))

    def test_the_archived_kotlin_clients_never_call_them(self):
        apps = ("apps", "shared")
        # Only the client library spells the paths, in its definitions.
        files = {line.split(":", 1)[0] for line in shipped(grep(SHIPPING, PATHS, *apps))}
        self.assertEqual({"shared/client/src/commonMain/kotlin/wordperch/client/WordPerchClient.kt",
                          "shared/client/src/commonMain/kotlin/wordperch/client/AdminClient.kt"}, files)
        # Nothing calls the local model status.
        calls = [line for line in shipped(grep(SHIPPING, r"localProviderStatus\(", *apps))
                 if "fun WordPerchClient.localProviderStatus" not in line]
        self.assertEqual([], calls)
        # The voice-bookmark calls are made by VoiceBookmarkTurn alone, which only the voice lab's own source set
        # uses: a separate build (`-PwordperchVoiceLab=true`), never a shipped app.
        bookmark = r"(prepare|undo|cancel)VoiceBookmark\(|\bvoiceBookmark\("
        users = {line.split(":", 1)[0] for line in shipped(grep(SHIPPING, bookmark, *apps))}
        self.assertEqual({"shared/client/src/commonMain/kotlin/wordperch/client/WordPerchClient.kt",
                          "shared/client/src/commonMain/kotlin/wordperch/client/VoiceBookmarkTurn.kt"}, users)
        turn = {line.split(":", 1)[0] for line in shipped(grep(SHIPPING, r"VoiceBookmarkTurn\b", *apps))}
        self.assertEqual(set(), {f for f in turn if not f.startswith((
            "apps/web-kmp/src/voiceLab/", "shared/client/src/commonMain/kotlin/wordperch/client/VoiceBookmarkTurn.kt"))})
        build = git("show", f"{SHIPPING}:apps/web-kmp/build.gradle.kts")
        self.assertIn('if (voiceLab) wasmJsMain.get().kotlin.setSrcDirs(listOf("src/voiceLab/kotlin"))', build)

    def test_frozen_flutter_builds_call_only_the_local_model_status(self):
        names = "|".join(RETIRED)
        # `Operation.x` through `Api`, or `.x(` through the typed `ApiCalls`.
        uses = rf"Operation\.({names})\b|\.({names})\("
        revisions = history()
        self.assertGreater(len(revisions), 1)
        for revision in revisions:
            with self.subTest(revision=revision[:8]):
                calls = [line for line in written(grep(revision, uses, FLUTTER)) if not line.startswith(VOICE_LAB)]
                self.assertEqual([], [line for line in calls if not line.startswith(ADMIN + ":")])
                self.assertEqual([], [line for line in calls if "OwnerSection(api, Operation.localProviderStatus,"
                                      not in line])
                self.assertEqual([], [line for line in written(grep(revision, PATHS, FLUTTER))
                                      if not line.startswith(VOICE_LAB)])
                # No reader, TV or native entry point reaches the voice lab.
                self.assertEqual([], [line for line in grep(revision, r"voice_lab", FLUTTER)
                                      if not line.startswith(VOICE_LAB)])
                if calls:
                    self.section_shows_its_error(revision)

    def section_shows_its_error(self, revision):
        """The frozen `OwnerSection` catches any failure and shows it with a retry instead of its content."""
        source = git("show", f"{revision}:{SECTION}")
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
