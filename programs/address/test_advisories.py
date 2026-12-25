"""The secure address's program is checked against Go's vulnerability database (programs/address/advisories)."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  first: no real account in a test
import importlib.machinery
import importlib.util
import json
import unittest

PATH = Path(__file__).with_name("advisories")
loader = importlib.machinery.SourceFileLoader("advisories", str(PATH))
advisories = importlib.util.module_from_spec(importlib.util.spec_from_loader("advisories", loader))
loader.exec_module(advisories)


def database(module, introduced, fixed):
    events = [{"introduced": introduced}] + ([{"fixed": fixed}] if fixed else [])
    entry = {"summary": "a stand-in", "affected": [{"package": {"name": module}, "ranges": [{"events": events}]}]}
    files = {"index/modules.json": [{"path": module, "vulns": [{"id": "GO-1", **({"fixed": fixed} if fixed else {})}]}],
             "ID/GO-1.json": entry}
    return lambda name: json.dumps(files[name])


class Advisories(unittest.TestCase):
    def test_a_problem_in_the_version_in_use_is_named_with_its_fix(self):
        used = {"tailscale.com": "v1.106.8"}
        found = advisories.problems(used, database("tailscale.com", "0", "1.106.9"))
        self.assertEqual(found, ["tailscale.com v1.106.8: GO-1, a stand-in (fixed in 1.106.9)"])
        self.assertIn("no fix yet", advisories.problems(used, database("tailscale.com", "1.100.0", None))[0])

    def test_a_problem_fixed_already_or_introduced_later_is_not(self):
        used = {"tailscale.com": "v1.106.8", "golang.org/x/exp": "v0.0.0-20260908205506-85c1c2202aba"}
        for introduced, fixed in (("0", "1.106.8"), ("0", "1.9.0"), ("1.107.0", None)):
            self.assertEqual(advisories.problems(used, database("tailscale.com", introduced, fixed)), [])
        newer = database("golang.org/x/exp", "0", "0.0.0-20260101000000-000000000000")
        self.assertEqual(advisories.problems(used, newer), [])

    def test_go_and_every_module_are_looked_up(self):
        used = advisories.in_use()
        self.assertEqual(used["stdlib"], json.loads(PATH.with_name("go.json").read_text())["version"])
        required = dict(line.split()[:2] for line in PATH.with_name("go.mod").read_text().splitlines()
                        if line.startswith("\t"))
        self.assertEqual({name: required[name] for name in used if name in required},
                         {name: version for name, version in used.items() if name in required})
        self.assertGreater(len(used), 25)


if __name__ == "__main__":
    unittest.main()
