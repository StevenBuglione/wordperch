#!/usr/bin/env python3
"""tools/release/agent-recipe accepts only a passing result for the exact recipe, and never publishes (#307)."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import contextlib
import copy
import hashlib
import importlib.machinery
import importlib.util
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
loader = importlib.machinery.SourceFileLoader("agent_recipe", str(ROOT / "tools/release/agent-recipe"))
agent_recipe = importlib.util.module_from_spec(importlib.util.spec_from_loader(loader.name, loader))
loader.exec_module(agent_recipe)
REGISTRY = "registry.example.org/recipes"


class AgentRecipeTest(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.folder = Path(temporary.name)
        self.recipe = self.folder / "recipe.json"
        document = json.loads((ROOT / "crates/agents/recipes/claude.json").read_text())
        self.assertEqual(set(document["downloads"]), {"linux/amd64", "linux/arm64"})
        self.recipe.write_text(json.dumps(document))
        self.document = document

    def result(self, platform, /, **changes):
        data = self.recipe.read_bytes()
        result = {
            "format": 1, "recipeSha256": hashlib.sha256(data).hexdigest(), "platform": platform,
            "programSha256": self.document["downloads"][platform]["sha256"], "uncommittedChanges": False,
            "checks": [{"name": name, "passed": True, "detail": ""} for name in agent_recipe.CHECKS], "passed": True,
        } | changes
        path = self.folder / f"{platform.replace('/', '-')}.json"
        path.write_text(json.dumps(result))
        return path

    def prepare(self, *results):
        said = io.StringIO()
        with contextlib.redirect_stdout(said), mock.patch("subprocess.run") as ran:
            folder = agent_recipe.prepare(self.recipe, results, REGISTRY, self.folder / "out")
            ran.assert_not_called()
        return folder, said.getvalue()

    def test_passing_results_prepare_a_folder_and_run_nothing(self):
        folder, said = self.prepare(self.result("linux/amd64"), self.result("linux/arm64"))
        self.assertEqual((folder / "recipe.json").read_bytes(), self.recipe.read_bytes())
        self.assertEqual(len(json.loads((folder / "qualification.json").read_text())), 2)
        self.assertIn("Nothing was published", said)
        self.assertIn(f"{REGISTRY}/claude", said)

    def test_a_result_must_pass_for_this_recipe_program_and_clean_source(self):
        failed = [{"name": name, "passed": name != "canary", "detail": ""} for name in agent_recipe.CHECKS]
        skipped = [check for check in failed if check["passed"]]
        for changes, why in (
            ({"recipeSha256": "0" * 64}, "another recipe"),
            ({"format": 2}, "another recipe"),
            ({"programSha256": "0" * 64}, "doesn't offer"),
            ({"platform": "linux/riscv64"}, "doesn't offer"),
            ({"passed": False}, "not every check passed"),
            ({"checks": failed}, "not every check passed"),
            ({"checks": skipped}, "not every check passed"),
            ({"checks": []}, "not every check passed"),
            ({"uncommittedChanges": True}, "uncommitted changes"),
        ):
            with self.subTest(changes=changes), self.assertRaisesRegex(agent_recipe.Refused, why):
                self.prepare(self.result("linux/amd64", **changes), self.result("linux/arm64"))
        self.assertFalse((self.folder / "out").exists())

    def test_every_platform_the_recipe_offers_needs_a_result(self):
        with self.assertRaisesRegex(agent_recipe.Refused, "No passing result for linux/arm64"):
            self.prepare(self.result("linux/amd64"))

    def test_a_changed_recipe_needs_a_new_result(self):
        results = [self.result("linux/amd64"), self.result("linux/arm64")]
        changed = copy.deepcopy(self.document) | {"revision": 99}
        self.recipe.write_text(json.dumps(changed))
        with self.assertRaisesRegex(agent_recipe.Refused, "another recipe"):
            self.prepare(*results)

    def test_files_are_matched_by_checksum_and_a_missing_one_names_its_source(self):
        file = self.folder / "program"
        file.write_bytes(b"synthetic")
        download = {"source": "https://vendor.example/program", "sha256": agent_recipe.sha256(file), "libraries": []}
        recipe = {"downloads": {"linux/amd64": download}, "unavailable": {"linux/arm64": "No checksum is published"}}
        agent_recipe.supply(recipe, "linux/amd64", [file], self.folder / "held")
        self.assertEqual((self.folder / "held" / download["sha256"]).read_bytes(), b"synthetic")
        with self.assertRaisesRegex(agent_recipe.Refused, "https://vendor.example/program"):
            agent_recipe.supply(recipe, "linux/amd64", [], self.folder / "missing")
        with self.assertRaisesRegex(agent_recipe.Refused, "No checksum is published"):
            agent_recipe.supply(recipe, "linux/arm64", [file], self.folder / "arm")

    def test_nightly_reports_a_candidate_it_could_not_check(self):
        good, bad = self.folder / "candidates/good", self.folder / "candidates/bad"
        for candidate in (good, bad):
            candidate.mkdir(parents=True)
            (candidate / "recipe.json").write_text("{}")
        stale = bad / f"result-{agent_recipe.architecture()}.json"
        stale.write_text("{}")

        def qualify(recipe, files, out, podman):
            if recipe.parent == bad:
                raise agent_recipe.Refused("No supplied file")
            return {"passed": True}

        with mock.patch.object(agent_recipe, "qualify", qualify), contextlib.redirect_stdout(io.StringIO()) as said:
            self.assertFalse(agent_recipe.nightly(self.folder / "candidates", "podman"))
        self.assertIn("1 of 2 candidates passed", said.getvalue())
        self.assertFalse(stale.exists())


if __name__ == "__main__":
    unittest.main()
