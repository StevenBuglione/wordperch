"""An app and a server of different versions keep working together through an update (#346).

Phone and TV apps update on their own schedule, so either side can be the newer one. For each version people may have,
this compares its API contract with this one, both ways round: that app against this server, and this app against that
server. Only calls the app makes count. A difference either app can't live with fails, unless HANDLED names the app test
that shows it copes.

A call this app makes and an older server doesn't have isn't a failure: every new feature is one. The older app has to
find every call it makes, except those the server answers with `app_update_required`.

    python3 -m unittest discover -s tests/integration -p test_app_versions.py

It reads git history only (no build, server or network), so it needs a clone with history.
"""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import copy
import json
from pathlib import Path
import re
import subprocess
import unittest

from app_versions import breaks, missing, operations

ROOT = Path(__file__).resolve().parents[2]
CONTRACT = "contracts/v2/setup.openapi.json"
APP = "apps/flutter/lib"
# The last version before a server could update itself. Every release tag joins it.
FIRST = "500fab1085e62e418ab8193f48123de700fb9adc"
UPDATES = "apps/flutter/test/server_updates_test.dart"
RECEIPTS = ("apps/flutter/test/plugin_receipt_test.dart", "a server that gave no receipt is sent none")
SPECIAL_DAYS = ("apps/flutter/test/special_days_page_test.dart", "a server from before says it needs an update")
HANDLED = {
    "GET /api/v2/admin/server-update: answer ServerUpdate.install may be managed, which the other side doesn't know":
        (UPDATES, "an install this app has no word for shows the version alone"),
    "GET /api/v2/admin/server-update: answer ServerUpdate.whatsNew is needed but never sent":
        (UPDATES, "a server from before Updates shows its version and no button"),
    "GET /api/v2/me/inbox: answer InboxItem.kind may be helper, which the other side doesn't know":
        ("crates/http/src/api/helpers/tests/timing.rs", "a_due_helper_tells_an_app_from_before_in_a_kind_it_knows"),
    "GET /api/v2/me/ai/tasks/events: answer AiTaskEvent.type may be changed, project, which the other side "
    "doesn't know":
        ("apps/flutter/test/unknown_task_event_test.dart", "an event this app has no word for is skipped"),
    "POST /api/v2/admin/home/dates: request AdminHomeDateInput.words is needed but may be left out": SPECIAL_DAYS,
    "POST /api/v2/admin/home/dates: request AdminHomeDateInput.words may be null, not only array":
        SPECIAL_DAYS,
    "POST /api/v2/admin/marketplace/{id}/get: request MarketplaceGet.receipt is refused": RECEIPTS,
    "POST /api/v2/admin/plugin-updates/{kind}/{id}/update: request MarketplaceGet.receipt is refused": RECEIPTS,
    "POST /api/v2/me/notebook/pages/{page}/changes: request NoteOperation may be NoteSetKind, which the other side "
    "can't read (NoteChangeBlock.block is needed but never sent)":
        ("apps/flutter/test/note_page_test.dart",
         "a server from before doesn’t offer to change what a page is about"),
}


def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, check=True).stdout


def versions():
    return [FIRST, *git("tag", "--list", "v*", "--contains", FIRST, "--merged", "HEAD").split()]


def contract(revision=None):
    return json.loads(git("show", f"{revision}:{CONTRACT}") if revision else (ROOT / CONTRACT).read_text())


def called(revision, api):
    """The calls the app's own code makes, as `Operation.x` or through the typed `ApiCalls`."""
    found = subprocess.run(["git", "grep", "-hoE", r"(Operation)?\.[a-z][A-Za-z0-9]+\b",
                            *([revision] if revision else []), "--", APP, f":!{APP}/*.g.dart"],
                           cwd=ROOT, capture_output=True, text=True, check=True).stdout
    names = {line.rsplit(".", 1)[1] for line in found.splitlines()}
    return {call for call, operation in operations(api).items() if operation["operationId"] in names}


class AppVersions(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if git("rev-parse", "--is-shallow-repository").strip() != "false":
            raise unittest.SkipTest("needs a clone with history (this one is shallow)")
        cls.now = contract()

    def handled(self, found, calls):
        return [one for one in found if one.split(": ")[0] in calls and one not in HANDLED]

    def test_an_app_from_before_works_with_this_server(self):
        for version in versions():
            with self.subTest(version=version):
                then = contract(version)
                calls = called(version, then)
                self.assertGreater(len(calls), 100)
                self.assertEqual([], [call for call in missing(then, self.now) if call in calls])
                self.assertEqual([], self.handled(breaks(then, self.now), calls))

    def test_this_app_works_with_a_server_from_before(self):
        calls = called(None, self.now)
        self.assertGreater(len(calls), 100)
        for version in versions():
            with self.subTest(version=version):
                self.assertEqual([], self.handled(breaks(self.now, contract(version)), calls))

    def test_the_app_from_before_updates_shows_an_install_it_has_no_word_for(self):
        source = git("show", f"{FIRST}:{APP}/domain/server_care.dart")
        self.assertRegex(source, r"install = switch \(data\['install'\]\) \{[^}]*\b_ => ServerInstall\.other,\s*\}")

    def test_every_difference_that_is_handled_is_real_and_has_its_app_test(self):
        real = set()
        for version in versions():
            then = contract(version)
            real |= {*breaks(then, self.now), *breaks(self.now, then)}
        self.assertEqual(set(), HANDLED.keys() - real)
        for file, name in HANDLED.values():
            test = rf"fn {name}\(" if file.endswith(".rs") else rf"'{re.escape(name)}'"
            self.assertRegex((ROOT / file).read_text(), test)


class Comparisons(unittest.TestCase):
    """A planted change of each kind is found on the side it breaks, and a harmless one on neither."""

    def setUp(self):
        self.old = {
            "paths": {"/a": {"post": {
                "operationId": "a",
                "requestBody": {"required": True, "content": {"application/json": {"schema": {"$ref": "#/c/Ask"}}}},
                "responses": {"200": {"content": {"application/json": {"schema": {"$ref": "#/c/Said"}}}}},
            }}},
            "c": {
                "Ask": {"type": "object", "additionalProperties": False, "required": ["name"],
                        "properties": {"name": {"type": "string"}, "mode": {"type": "string", "enum": ["one"]}}},
                "Said": {"type": "object", "required": ["id", "state", "parts"], "properties": {
                    "id": {"type": "integer"}, "state": {"type": "string", "enum": ["on", "off"]},
                    "note": {"type": "string"},
                    "parts": {"type": "array", "items": {"oneOf": [{"$ref": "#/c/Text"}, {"$ref": "#/c/Said"}]}}}},
                "Text": {"type": "object", "required": ["type"], "properties": {"type": {"const": "text"}}},
            },
        }
        self.new = copy.deepcopy(self.old)
        self.ask, self.said = self.new["c"]["Ask"], self.new["c"]["Said"]

    def found(self, older_app=(), newer_app=()):
        for app, server, expected in ((self.old, self.new, older_app), (self.new, self.old, newer_app)):
            found = breaks(app, server)
            self.assertEqual(len(expected), len(found), found)
            for part, problem in zip(expected, found):
                self.assertIn(part, problem)

    def test_the_same_contract_has_no_break(self):
        self.found()

    def test_a_field_the_app_may_ignore_is_no_break(self):
        self.said["properties"]["extra"] = {"type": "string"}
        self.found()

    def test_a_promised_answer_that_goes_away(self):
        self.said["required"].remove("id")
        self.found(older_app=["Said.id is needed but may be left out"])

    def test_a_new_promise_an_older_server_never_made(self):
        self.said["properties"]["extra"] = {"type": "string"}
        self.said["required"].append("extra")
        self.found(newer_app=["Said.extra is needed but never sent"])

    def test_a_new_word_in_an_answer(self):
        self.said["properties"]["state"]["enum"].append("resting")
        self.found(older_app=["Said.state may be resting"])

    def test_a_null_in_an_answer(self):
        self.said["properties"]["note"]["type"] = ["string", "null"]
        self.found(older_app=["Said.note may be null"])

    def test_a_new_kind_of_part_in_an_answer(self):
        self.new["c"]["Card"] = {"type": "object", "required": ["type"], "properties": {"type": {"const": "card"}}}
        self.said["properties"]["parts"]["items"]["oneOf"].append({"$ref": "#/c/Card"})
        self.found(older_app=["Said.parts[] may be Card"])

    def test_a_field_the_server_now_needs(self):
        self.ask["properties"]["why"] = {"type": "string"}
        self.ask["required"].append("why")
        self.found(older_app=["Ask.why is needed but never sent"], newer_app=["Ask.why is refused"])

    def test_a_word_the_server_no_longer_takes(self):
        self.ask["properties"]["mode"]["enum"] = ["two"]
        self.found(older_app=["Ask.mode may be one"], newer_app=["Ask.mode may be two"])

    def test_a_call_that_goes_away(self):
        self.new["paths"] = {}
        self.assertEqual(["POST /a"], missing(self.old, self.new))


if __name__ == "__main__":
    unittest.main()
