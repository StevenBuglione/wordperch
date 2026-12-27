"""The household tool once WordPerch's own manager runs the server, with a stand-in for the manager."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
from contextlib import nullcontext
import fcntl
import io
import json
import os
from pathlib import Path
import runpy
import subprocess
import tarfile
import tempfile
import unittest
from unittest.mock import Mock, patch

ROOT = Path(__file__).resolve().parents[2]
FIRST, NEXT = "a" * 40, "b" * 40

# Keeps what it was asked beside its record. `fail` there makes the named command fail like the real one.
STUB_MANAGER = """#!/usr/bin/env python3
import json, os, re, sys, tarfile
from pathlib import Path
root = Path(os.environ["WORDPERCH_MANAGED_HOME"])
words = [word for word in sys.argv[1:] if word != "--json"]
with (root / "asked.jsonl").open("a") as asked:
    asked.write(json.dumps([words, (root / "settings.env").read_text()]) + "\\n")
record = json.loads((root / "installation.json").read_text())
if (root / "fail").exists() and (root / "fail").read_text() == words[0]:
    print(json.dumps({"format": 1, "command": words[0], "ok": False,
                      "problem": {"code": "update_went_back", "message": "The new version didn't become ready."}}))
    sys.exit(6)
if words[0] == "update":
    with tarfile.open(words[2]) as bundle:
        made = json.load(bundle.extractfile("manifest.json"))
    record["release"] = {"build": made["build"], "commit": made["commit"]}
    (root / "installation.json").write_text(json.dumps(record))
print(json.dumps({"format": 1, "command": words[0], "ok": True, "result": {"ready": True, "release": record["release"]}}))
"""


def bundle(path, number, commit):
    files = io.BytesIO()
    with tarfile.open(fileobj=files, mode="w:zst") as inner:
        inner.addfile(tarfile.TarInfo("bin/wordperch"), io.BytesIO())
    with tarfile.open(path, "w") as outer:
        for name, data in (("wordperch", b"#!/bin/sh\necho \"$@\" > \"$SEEN\"\n"), ("files.tar.zst", files.getvalue()),
                           ("manifest.json", json.dumps({"build": number, "commit": commit}).encode())):
            held = tarfile.TarInfo(name)
            held.size, held.mode = len(data), 0o755
            outer.addfile(held, io.BytesIO(data))
    return path


class ManagedTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.home, self.root = Path(folder.name) / "stable", Path(folder.name) / "wordperch"
        for path in ("releases/200", "agents"):
            (self.home / path).mkdir(parents=True)
        self.home.chmod(0o700)
        (self.home / "releases/200/release.json").write_text(json.dumps({"commit": FIRST}))
        (self.home / "current").symlink_to("releases/200")
        (self.home / ".maintenance").touch()
        (self.root / "manager/current").mkdir(parents=True)
        (self.root / "current/server").mkdir(parents=True)
        (self.root / "data/plugins").mkdir(parents=True)
        manager = self.root / "manager/current/wordperch-manager"
        manager.write_text(STUB_MANAGER)
        manager.chmod(0o700)
        self.settings = self.root / "settings.env"
        self.settings.write_text('WORDPERCH_CODEX_PROGRAM="/old"\nWORDPERCH_PUBLIC_ORIGIN="https://books.example.com"\n')
        set_up = patch.dict(os.environ, WORDPERCH_HOME=str(self.home), WORDPERCH_MANAGED_HOME=str(self.root))
        set_up.start()
        self.addCleanup(set_up.stop)
        self.h = runpy.run_path(str(ROOT / "tools/release/household"))
        self.names = self.h["main"].__globals__
        self.taken()

    def taken(self, complete=True, folder=None, build=201):
        (self.root / "installation.json").write_text(json.dumps({
            "complete": complete, "release": {"build": build, "commit": FIRST},
            "tookOver": {"old": {"folder": str(folder or self.home)}}}))

    def asked(self):
        path = self.root / "asked.jsonl"
        return [json.loads(line) for line in path.read_text().splitlines()] if path.exists() else []

    def words(self):
        return [words[0] for words, _ in self.asked()]

    def tool(self, commit, **more):
        """The household's own functions, with nothing that builds, signs, asks the network or restarts."""
        def make_bundle(*args, cwd=None, env=None):
            if args[0] == "tools/release/bundle":
                number = env["WORDPERCH_BUILD_NUMBER"]
                bundle(Path(args[args.index("--output") + 1]) / f"wordperch-0.1.0-{number}-linux-x86_64.tar", int(number),
                       env["WORDPERCH_COMMIT"])
        source = Path(self.home.parent) / "source/plugins/shelf"
        source.mkdir(parents=True, exist_ok=True)
        (source / "openlibrary.wasm").write_bytes(b"plugin")
        (self.root / "data/plugins/openlibrary.wasm").write_bytes(b"plugin")
        fakes = dict(main_commit=lambda report, server_only: commit, gate_passed=lambda commit: True,
                     release_source=lambda commit: nullcontext(source.parents[1]), flutter_source=Mock(),
                     full_checks=lambda tested: [], build_flutter_web=lambda src, number: src, run=Mock(side_effect=make_bundle),
                     start_archive=Mock(), iphone=Mock(), still_on_main=Mock(), ready=Mock(), verify_private_reader=Mock(),
                     maintenance_only=lambda before, after: False, active_build=lambda: 200, iphone_config=Mock(),
                     named_commit=lambda name: name, lower_priority=Mock(),
                     ai_environment=lambda view, report, unless=None: None)
        return patch.dict(self.names, {**fakes, **more})

    def household(self, *words):
        with patch.object(sys, "argv", ["household", *words]), patch.object(os, "chdir"):
            return self.names["main"]()

    def test_only_a_finished_takeover_of_this_household_changes_the_tool(self):
        self.assertTrue(self.names["taken"]())
        for record in (dict(complete=False), dict(folder="/home/ada/other")):
            self.taken(**record)
            self.assertFalse(self.names["taken"]())
        (self.root / "installation.json").unlink()
        self.assertFalse(self.names["taken"]())

    def test_what_belonged_to_the_old_server_is_refused_with_what_to_do_instead(self):
        for words in (["backup"], ["daily"], ["rollback"], ["promote", "200"], ["restore", "x"], ["rehearse", "200"]):
            with self.assertRaisesRegex(RuntimeError, "WordPerch's own manager runs this server now"):
                self.household(*words)
        self.assertEqual([], self.asked())
        self.assertEqual("200", (self.home / "current").resolve().name)

    def test_one_command_builds_a_bundle_hands_it_over_and_updates_the_phone(self):
        with self.tool(NEXT):
            self.household("update")
            self.assertEqual([(202,), (202,)], [call.args for call in self.names["iphone"].call_args_list])
            self.assertEqual({"commit": NEXT, "install": True}, self.names["iphone"].call_args.kwargs)
        self.assertEqual({"build": 202, "commit": NEXT}, json.loads((self.root / "installation.json").read_text())["release"])
        self.assertEqual(1, self.words().count("update"))
        self.assertEqual("200", (self.home / "current").resolve().name, "the old folder stays as it is")

        with self.tool(NEXT):
            self.household("update", "--server-only")
            self.names["run"].assert_not_called()
            self.names["iphone"].assert_not_called()
        self.assertEqual(1, self.words().count("update"), "the same commit isn't installed twice")

    def test_a_bundle_that_was_made_is_used_after_an_interruption(self):
        with self.tool(NEXT):
            (self.root / "fail").write_text("update")
            with self.assertRaisesRegex(RuntimeError, "didn't become ready"):
                self.household("update", "--server-only")
            (self.root / "fail").unlink()
            self.household("update", "--server-only")
            self.assertEqual(1, self.names["run"].call_count)

    def bundles(self):
        return sorted(path.name for path in (self.home / "bundles").glob("*.tar"))

    def built(self):
        """What ran beside the bundle: the checks."""
        return [call.args[0] for call in self.names["run"].call_args_list if call.args[0] != "tools/release/bundle"]

    def test_preparing_makes_the_bundle_and_the_phone_app_and_installs_nothing(self):
        record = (self.root / "installation.json").read_text()
        with self.tool(NEXT):
            self.household("prepare", NEXT)
            self.names["lower_priority"].assert_called_once_with()
            self.names["start_archive"].assert_called_once_with(202, NEXT)
            self.names["iphone"].assert_called_once_with(202, commit=NEXT)
            self.names["still_on_main"].assert_not_called()
        self.assertEqual(["wordperch-0.1.0-202-linux-x86_64.tar"], self.bundles())
        self.assertEqual({"status"}, set(self.words()), "the manager was only asked what runs")
        self.assertEqual(record, (self.root / "installation.json").read_text())

    def test_an_update_to_the_prepared_commit_uses_it(self):
        with self.tool(NEXT):
            self.household("prepare", NEXT)
        with self.tool(NEXT):
            self.household("update")
            self.names["run"].assert_not_called()
            self.names["start_archive"].assert_not_called()
            self.assertEqual([{"commit": NEXT}, {"commit": NEXT, "install": True}],
                             [call.kwargs for call in self.names["iphone"].call_args_list])
        self.assertEqual({"build": 202, "commit": NEXT}, json.loads((self.root / "installation.json").read_text())["release"])

    def test_an_update_to_any_other_commit_builds_its_own(self):
        other = "c" * 40
        with self.tool(NEXT):
            self.household("prepare", NEXT)
        with self.tool(other):
            self.household("update")
            self.names["start_archive"].assert_called_once_with(203, other)
            self.assertEqual(1, self.names["run"].call_count)
        self.assertEqual({"build": 203, "commit": other}, json.loads((self.root / "installation.json").read_text())["release"])

    def test_a_bundle_that_is_not_what_its_note_says_is_built_again(self):
        for spoil in (lambda path: bundle(path, 202, "c" * 40), lambda path: bundle(path, 207, NEXT),
                      lambda path: path.write_bytes(b"half a bundle"), lambda path: path.unlink()):
            with self.subTest(), self.tool(NEXT):
                self.taken()
                self.household("prepare", NEXT, "--server-only")
                spoil(self.home / "bundles" / self.bundles()[-1])
                self.names["run"].reset_mock()
                self.household("update", "--server-only")
                self.assertEqual(1, self.names["run"].call_count)
                for path in (self.home / "bundles").glob("*.*"):
                    path.unlink()

    def test_checks_the_gate_has_not_done_run_before_the_prepared_bundle_is_installed(self):
        checks = lambda tested: [] if tested else [("tools/dev/rust-gate", "release")]  # noqa: E731
        with self.tool(NEXT, gate_passed=lambda commit: False, full_checks=checks):
            self.household("prepare", NEXT, "--server-only")
            self.assertEqual([], self.built(), "the gate may still be running")
            failing = subprocess.CalledProcessError(1, "rust-gate")
            with patch.dict(self.names, run=Mock(side_effect=failing)), self.assertRaises(subprocess.CalledProcessError):
                self.household("update", "--server-only")
            self.assertNotIn("update", self.words())
            self.household("update", "--server-only")
            self.assertEqual(["tools/dev/rust-gate"], self.built())
        self.assertIn("update", self.words())

    def test_a_gate_that_passed_since_needs_no_second_check(self):
        checks = lambda tested: [] if tested else [("tools/dev/rust-gate", "release")]  # noqa: E731
        with self.tool(NEXT, gate_passed=lambda commit: False, full_checks=checks):
            self.household("prepare", NEXT, "--server-only")
        with self.tool(NEXT, full_checks=checks):
            self.household("update", "--server-only")
            self.names["run"].assert_not_called()

    def test_preparing_twice_builds_once_and_only_repeats_the_phone_app_that_failed(self):
        with self.tool(NEXT):
            self.names["iphone"].side_effect = RuntimeError("the Mac sleeps")
            with self.assertRaisesRegex(RuntimeError, "server bundle 202 is prepared, but its iPhone app isn't"):
                self.household("prepare", NEXT)
            self.names["iphone"].side_effect = None
            self.household("prepare", NEXT)
            self.assertEqual(1, self.names["run"].call_count)
            self.assertEqual(1, self.names["start_archive"].call_count)
            self.assertEqual(2, self.names["iphone"].call_count)

    def test_preparing_what_already_runs_does_nothing(self):
        for more in ({}, {"maintenance_only": lambda before, after: True}):
            with self.tool(NEXT, **more):
                self.household("prepare", NEXT if more else FIRST)
                for name in ("run", "iphone", "start_archive"):
                    self.names[name].assert_not_called()

    def test_preparing_waits_for_nobody_and_an_update_waits_for_a_preparation(self):
        with self.tool(NEXT):
            keeper = self.names["managed"].Managed(self.names)
            with keeper.making(), self.assertRaisesRegex(RuntimeError, "Another build for this household is running"):
                self.household("prepare", NEXT)
            self.names["run"].assert_not_called()
            told = []
            with (self.home / ".making").open("a") as held:
                fcntl.flock(held, fcntl.LOCK_EX)
                release = lambda message: (told.append(message), fcntl.flock(held, fcntl.LOCK_UN))  # noqa: E731
                with keeper.making(release):
                    pass
            self.assertEqual(1, len(told))

    def test_old_bundles_go_but_never_the_one_that_runs(self):
        with self.tool(NEXT):
            self.household("update", "--server-only")
        for letter in "cdefg":
            with self.tool(letter * 40):
                self.household("prepare", letter * 40, "--server-only")
        self.assertEqual([202, 205, 206, 207], [int(name.split("-")[2]) for name in self.bundles()])
        self.assertTrue((self.home / "bundles/plugins-202").is_dir())
        self.assertFalse((self.home / "bundles/plugins-203").exists())

    def test_preparing_needs_the_manager_and_a_commit_that_is_here(self):
        here, before = self.home.parent / "checkout", os.getcwd()
        self.addCleanup(os.chdir, before)
        subprocess.run(["git", "init", "--quiet", here], check=True)
        os.chdir(here)
        subprocess.run(["git", "-c", "user.name=Ada", "-c", "user.email=ada@example.com", "-c", "core.hooksPath=/dev/null",
                        "commit", "--quiet", "--allow-empty", "-m", "first"], check=True)
        self.assertRegex(self.h["named_commit"]("HEAD"), "^[0-9a-f]{40}$")
        for name in ("nowhere", "--help", FIRST):
            with self.assertRaisesRegex(RuntimeError, f"has no commit {name}"):
                self.h["named_commit"](name)
        self.taken(complete=False)
        with self.tool(NEXT), self.assertRaisesRegex(RuntimeError, "once WordPerch's own manager runs this server"):
            self.household("prepare", NEXT)

    def test_a_preparation_leaves_the_computer_to_others(self):
        with patch.object(os, "nice") as nice, patch.object(os, "cpu_count", return_value=24), \
                patch.dict(os.environ, NIX_CONFIG="warn-dirty = false"):
            self.h["lower_priority"]()
            nice.assert_called_once_with(19)
            self.assertEqual("warn-dirty = false\ncores = 12\nmax-jobs = 1", os.environ["NIX_CONFIG"])

    def test_a_dry_run_builds_and_changes_nothing(self):
        with self.tool(NEXT):
            self.household("update", "--dry-run")
            for name in ("run", "iphone", "start_archive"):
                self.names[name].assert_not_called()
        self.assertEqual({"status"}, set(self.words()))

    def test_the_status_and_a_dry_run_say_when_the_phones_signing_runs_out(self):
        from datetime import datetime, timedelta, timezone
        until = datetime.now(timezone.utc) + timedelta(days=5, hours=1)
        (self.home / "iphone-signing.json").write_text(json.dumps({"build": 201, "until": until.isoformat()}))
        with self.tool(NEXT), patch("builtins.print") as said:
            self.household("update", "--dry-run")
            self.names["status"](False)
            self.names["iphone"].assert_not_called()
        lines = [str(call.args[0]) for call in said.call_args_list]
        self.assertEqual(2, sum("signing runs out in 5 days" in line for line in lines), lines)

    def test_ai_settings_replace_only_their_own_lines_and_come_back_when_the_update_fails(self):
        before = self.settings.read_text()
        text = "# from x\nexport WORDPERCH_AI_PROVIDERS=codex\nexport WORDPERCH_CODEX_PROGRAM='/new one'\n"
        with self.tool(NEXT, ai_environment=lambda view, report, unless=None: text):
            (self.root / "fail").write_text("update")
            with self.assertRaises(RuntimeError):
                self.household("update", "--server-only")
            self.assertEqual(before, self.settings.read_text())
            self.assertEqual(["stop", "start"], self.words()[-2:])
            (self.root / "fail").unlink()
            self.household("update", "--server-only")
        self.assertEqual('WORDPERCH_PUBLIC_ORIGIN="https://books.example.com"\nWORDPERCH_AI_PROVIDERS="codex"\n'
                         'WORDPERCH_CODEX_PROGRAM="/new one"\n', self.settings.read_text())
        self.assertEqual(0o600, self.settings.stat().st_mode & 0o777)

    def test_the_phone_and_the_status_follow_the_manager(self):
        with self.tool(FIRST):
            self.household("push-iphone")
            self.names["iphone"].assert_called_once_with(201, commit=FIRST, install=True)
            self.names["status"](True)
            self.names["iphone"].assert_called_with(201, commit=FIRST, status_only=True)

    def test_scripts_get_the_running_build_before_and_after_the_switch(self):
        self.taken(complete=False)
        self.assertEqual(self.h["running"](), {"build": 200, "commit": FIRST})
        self.taken()
        self.assertEqual(self.h["running"](), {"build": 201, "commit": FIRST})

    def test_the_status_during_an_update_names_the_managers_build(self):
        (self.root / "current").rename(self.root / "0.1.0-201-0123456789ab")
        (self.root / "current").symlink_to("0.1.0-201-0123456789ab")
        with self.h["maintenance"]("update"), patch("builtins.print") as said, self.assertRaises(SystemExit) as ended:
            self.h["status"](False)
        self.assertEqual(ended.exception.code, os.EX_TEMPFAIL)
        self.assertIn(("Selected server build", "201"), [call.args for call in said.call_args_list])

    def test_the_switch_runs_the_bundles_own_manager_with_the_lock_free(self):
        self.taken(complete=False)
        seen = self.home.parent / "seen"
        with self.tool(NEXT), patch.dict(os.environ, SEEN=str(seen)):
            self.household("takeover", "--dry-run")
            made = self.home / "bundles/wordperch-0.1.0-201-linux-x86_64.tar"
            self.assertEqual(f"takeover --from {self.home} --file {made} --unsigned --dry-run", seen.read_text().strip())
            self.household("takeover")
            self.assertEqual(f"takeover --from {self.home} --file {made} --unsigned", seen.read_text().strip())
            self.assertEqual(1, self.names["run"].call_count, "the preview's bundle is the one that is installed")
        self.taken()
        self.household("takeover", "--go-back")
        self.assertEqual(["takeover", "--go-back"], self.asked()[-1][0])

    def test_a_bundle_whose_programs_do_not_start_here_is_explained(self):
        self.taken(complete=False)
        with self.tool(NEXT), patch.object(subprocess, "run", side_effect=FileNotFoundError):
            with self.assertRaisesRegex(RuntimeError, "programs.nix-ld.enable"):
                self.household("takeover")

    def test_a_copy_of_the_tool_without_its_neighbour_still_makes_the_old_backup(self):
        alone = self.home / "household"
        alone.write_bytes((ROOT / "tools/release/household").read_bytes())
        with patch.object(sys, "path", [path for path in sys.path if "tools/release" not in path]), \
                patch.dict(sys.modules):
            sys.modules.pop("managed", None)
            names = runpy.run_path(str(alone))
        self.assertIsNone(names["managed"])
        self.assertFalse(names["taken"]())


if __name__ == "__main__":
    unittest.main()
