"""Checks the parts of tools/dev/look that need no phone: its arguments, its choice of a machine and whose phone it stops."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import contextlib
import importlib.machinery
import importlib.util
import io
import json
import os
from pathlib import Path
import subprocess
import tempfile
import threading
import time
import unittest
from unittest import mock

INVENTORY = """
[machines.fast]
ssh = "someone@fast.invalid"
roles = ["build", "android"]
slots = 2
[machines.here]
local = true
roles = ["build"]
dir = "/nowhere"
[machines.small]
ssh = "someone@small.invalid"
roles = ["build"]
[machines.household]
ssh = "someone@household.invalid"
roles = ["build", "android", "no-dev"]
"""
PHONES = """
[fast]
phones = 2
leave_gb = 2
port = 5710
folder = "phones"
[here]
phones = 1
leave_gb = 12
port = 5700
"""


def load():
    loader = importlib.machinery.SourceFileLoader("look", str(Path(__file__).resolve().parent / "look"))
    module = importlib.util.module_from_spec(importlib.util.spec_from_loader(loader.name, loader))
    loader.exec_module(module)
    return module


class Look(unittest.TestCase):
    def setUp(self):
        made = tempfile.TemporaryDirectory()
        self.addCleanup(made.cleanup)
        self.folder = Path(made.name).resolve()
        (self.folder / "machines.toml").write_text(INVENTORY)
        (self.folder / "phones.toml").write_text(PHONES)
        chosen = mock.patch.dict(os.environ, WORDPERCH_MACHINES=str(self.folder / "machines.toml"), WORDPERCH_PHONES=str(self.folder))
        chosen.start()
        self.addCleanup(chosen.stop)
        for name in ("LOOK_NAME", "LOOK_ON"):
            os.environ.pop(name, None)
        self.look = load()

    def refusal(self, work, *args):
        with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as stopped:
            work(*args)
        return str(stopped.exception)

    def names(self, rooms):
        return [m["name"] for m in self.look.order(self.look.machines(), rooms)]


class Arguments(Look):
    def read(self, *words):
        return self.look.reading().parse_args(words)

    def test_presses_have_their_usual_lengths(self):
        self.assertEqual(self.read("hold", "10", "20").ms, 700)
        self.assertEqual(self.read("drag", "1", "2", "3", "4").ms, 300)
        self.assertEqual(self.read("drag", "1", "2", "3", "4", "250").ms, 250)

    def test_a_film_takes_its_steps_as_they_are_written(self):
        arg = self.read("film", "turn.mp4", "4", "drag 1 2 3 4", "wait 1")
        self.assertEqual((arg.file, arg.seconds, arg.steps), (Path("turn.mp4"), 4, ["drag 1 2 3 4", "wait 1"]))

    def test_the_name_comes_from_the_option_or_the_environment(self):
        self.assertIsNone(self.read("start").name)
        self.assertEqual(self.read("--name", "second", "start").name, "second")
        with mock.patch.dict(os.environ, LOOK_NAME="third"):
            self.assertEqual(self.read("start").name, "third")

    def test_steps_reach_the_phone_in_pixels(self):
        phone = mock.Mock()
        self.look.act(phone, ["tap 10 20", "hold 1 2", "drag 1 2 3 4 250", 'type "two words"', "key back"])
        self.assertEqual([call.args[0] for call in phone.shell.call_args_list], [
            "input tap 30 60", "input swipe 3 6 3 6 700", "input swipe 3 6 9 12 250", "input text two%swords", "input keyevent BACK"])

    def test_an_unknown_step_is_refused(self):
        self.assertIn("can't be a step", self.refusal(self.look.act, mock.Mock(), ["swim 1 2"]))


class Machines(Look):
    def test_a_calm_machine_goes_first_in_the_listed_order(self):
        self.assertEqual(self.names({"fast": (20, .5), "here": (40, .1)}), ["fast", "here"])
        self.assertEqual(self.names({"fast": (20, 3), "here": (40, .1)}), ["here", "fast"])

    def test_the_least_loaded_goes_first_when_all_are_busy(self):
        self.assertEqual(self.names({"fast": (20, 4), "here": (40, 2)}), ["here", "fast"])

    def test_a_machine_without_memory_or_an_answer_is_left_out(self):
        self.assertEqual(self.names({"fast": (5.9, .1), "here": (16, .1)}), ["here"])
        self.assertEqual(self.names({"fast": None, "here": (15.9, .1)}), [])

    def test_each_place_is_held_once(self):
        fast = self.look.machine_named("fast")
        first, second = self.look.free_slot(fast), self.look.free_slot(fast)
        self.assertEqual((first[0], second[0]), (0, 1))
        self.assertIsNone(self.look.free_slot(fast))
        first[1].close()
        again = self.look.free_slot(fast)
        self.assertEqual(again[0], 0)
        again[1].close()
        second[1].close()

    def test_a_reserved_machine_is_left_out_with_the_reason_until_it_ends(self):
        said = io.StringIO()
        with contextlib.redirect_stderr(said):
            self.look.reserve("fast", 10, "someone", "timing a page turn")
            told = set()
            self.assertEqual([m["name"] for m in self.look.unreserved(told)], ["here"])
            self.look.unreserved(told)
        self.assertEqual(said.getvalue().count("reserved for someone"), 1)
        self.assertIn("timing a page turn", said.getvalue())
        self.assertIn("already reserved for someone", self.refusal(self.look.reserve, "fast", 5, "another", "a film"))
        with mock.patch.object(self.look.time, "time", return_value=time.time() + 601):
            self.assertEqual(len(self.look.unreserved(set())), 2)

    def test_one_machine_can_be_asked_for(self):
        with mock.patch.dict(os.environ, LOOK_ON="here"):
            self.assertEqual([m["name"] for m in self.look.unreserved(set())], ["here"])
        with mock.patch.dict(os.environ, LOOK_ON="elsewhere"):
            self.assertIn("elsewhere runs no phones", self.refusal(self.look.unreserved, set()))

    def test_machines_come_from_the_inventory_only(self):
        (self.folder / "phones.toml").write_text('[stranger]\nport = 5700\nfolder = "phones"\n')
        self.assertIn("stranger, which isn't in", self.refusal(load().machines))
        (self.folder / "phones.toml").write_text('[household]\nport = 5700\nfolder = "phones"\n')
        self.assertIn("marked no-dev", self.refusal(load().machines))

    def test_the_phones_lie_beside_this_computers_builds_by_default(self):
        with mock.patch.dict(os.environ):
            del os.environ["WORDPERCH_PHONES"]
            self.assertEqual(load().home(), Path("/nowhere/look"))

    def test_apps_are_built_only_where_the_android_sdk_is(self):
        self.assertEqual(list(self.look.builders(self.look.inventory())), ["fast", "here"])

    def test_a_builder_is_full_when_every_lock_of_it_is_held(self):
        fast, lock = self.look.inventory()["fast"], self.look.lock_module()
        with lock.held("machine-fast", "a job"):
            self.assertTrue(self.look.has_place("fast", fast))
            with lock.held("machine-fast-1", "another job"):
                self.assertFalse(self.look.has_place("fast", fast))
        self.assertTrue(self.look.has_place("fast", fast))


FROZEN = """
"main" sysTid=1
#00 pc 01  libc.so (__epoll_pwait+10)
"RenderThread" sysTid=2
#00 pc 01  libc.so (read+7)
#01 pc 02  vulkan.ranchu.so (qemu_pipe_read+18)
#02 pc 03  vulkan.ranchu.so (gfxstream::vk::VkEncoder::vkQueueWaitIdle(VkQueue_T*, unsigned int)+234)
#03 pc 04  vulkan.ranchu.so (gfxstream::vk::ResourceTracker::on_vkQueueSubmit(void*, VkResult)+1)
"1.raster" sysTid=3
#00 pc 01  libc.so (syscall+24)
"""
IDLE = FROZEN.replace("RenderThread", "Other").replace("1.raster", "RenderThread")


class StandingStill(Look):
    def told(self, *threads, screens=()):
        """What `look` says when it gives up, on a phone whose threads and screen read like this."""
        answers, screens = iter(threads), iter(screens)
        phone = mock.Mock(folder=self.folder)
        phone.shell.side_effect = lambda command, **_: next(answers) if "debuggerd" in command else next(screens, "")
        with mock.patch.object(self.look.time, "sleep"):
            return self.refusal(self.look.give_up, phone, "Signing in didn't reach Home.")

    def test_the_emulators_freeze_is_named(self):
        self.assertIn("isn't the app's fault", self.told(FROZEN, FROZEN))
        self.assertIn("RenderThread", (self.folder / "threads.txt").read_text())

    def test_a_drawing_thread_that_goes_on_is_not_the_emulators_freeze(self):
        for threads in ((FROZEN, IDLE), (IDLE, FROZEN), (IDLE, IDLE), ("", "")):
            self.assertIn("Look for the cause in the app", self.told(*threads))

    def test_a_screen_that_can_be_read_is_told_even_after_failed_readings(self):
        seen = '<hierarchy><node text="Username" bounds="[0,0][3,3]"/></hierarchy>'
        for screens in ([seen], ["", "", "", seen]):
            self.assertIn("['Username']", self.told(IDLE, IDLE, screens=screens))

    def test_an_earlier_reading_is_thrown_away_before_the_next(self):
        phone = mock.Mock()
        phone.shell.return_value = ""
        self.assertEqual(self.look.screen(phone), [])
        command = phone.shell.call_args.args[0]
        self.assertLess(command.index("rm -f /data/local/tmp/look.xml"), command.index("uiautomator dump"))


def field(name, focused):
    return f'<node text="" hint="{name}" focused="{str(focused).lower()}" bounds="[0,0][3,3]"/>'


class Typing(Look):
    def typed(self, *screens, **more):
        """The commands `fill` sends for "Password" while the screen reads like this, the last one from then on."""
        left, sent = list(screens), []

        def shell(command, **_):
            sent.append(command.split()[1] if command.startswith("input") else "look")
            return f"<hierarchy>{left.pop(0) if len(left) > 1 else left[0]}</hierarchy>" if "uiautomator" in command else ""
        phone = mock.Mock(folder=self.folder)
        phone.shell.side_effect = shell
        clock = iter(range(0, 10_000, 2))
        with mock.patch.object(self.look.time, "sleep"), mock.patch.object(self.look.time, "monotonic", lambda: next(clock)):
            try:
                self.look.fill(phone, "Password", "a lamp", **more)
            except SystemExit as stopped:
                return sent, str(stopped)
        return sent, ""

    def test_it_waits_until_the_field_has_the_cursor(self):
        elsewhere, here = field("Username", True) + field("Password", False), field("Username", False) + field("Password", True)
        self.assertEqual(self.typed(elsewhere, elsewhere, here), (["look", "tap", "look", "look", "text"], ""))

    def test_a_tap_that_missed_is_done_again(self):
        elsewhere, here = field("Username", True) + field("Password", False), field("Password", True)
        self.assertEqual(self.typed(*[elsewhere] * 5, here)[0].count("tap"), 2)

    def test_nothing_is_typed_into_another_field(self):
        sent, told = self.typed(field("Username", True) + field("Password", False), tap=False)
        self.assertNotIn("text", sent)
        self.assertNotIn("tap", sent)
        self.assertIn("Password didn't get the cursor", told)


class Stopping(Look):
    def setUp(self):
        super().setUp()
        self.keeper = subprocess.Popen(["sleep", "60"])
        threading.Thread(target=self.keeper.wait, daemon=True).start()
        self.addCleanup(self.keeper.kill)
        self.phone = self.look.Phone("mine")
        self.phone.folder.mkdir(parents=True)
        self.phone.file.write_text(json.dumps(dict(machine="here", port=5700, keeper=self.keeper.pid, since=0, root="/work/mine")))

    def stop(self, root, on_purpose):
        with mock.patch.object(self.look, "worktree", return_value=Path(root)), contextlib.redirect_stderr(io.StringIO()):
            self.look.stop(self.phone, on_purpose)

    def test_another_worktrees_phone_is_refused(self):
        self.assertIn("was started from /work/mine", self.refusal(self.stop, "/other/mine", False))
        self.assertIsNone(self.keeper.poll())
        self.assertTrue(self.phone.info)

    def test_your_own_phone_stops(self):
        self.stop("/work/mine", False)
        self.assertIsNone(self.phone.info)

    def test_another_phone_stops_when_it_is_named(self):
        self.stop("/other/mine", True)
        self.assertIsNone(self.phone.info)


if __name__ == "__main__":
    unittest.main()
