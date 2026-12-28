"""A full graphics card must be named, and never look like a fault of the app. Run with python3 -I tools/dev/test_graphics_room.py."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import contextlib
import io
import subprocess
import unittest
from unittest import mock

import graphics_room


def card(free, *users):
    listed = "".join(f"<process_info><pid>{pid}</pid><process_name>{name}</process_name><used_memory>{used}</used_memory>"
                     "</process_info>" for pid, name, used in users)
    return (f"<gpu><fb_memory_usage><total>8192 MiB</total><used>{8192 - free} MiB</used><free>{free} MiB</free></fb_memory_usage>"
            f"<bar1_memory_usage><free>1 MiB</free></bar1_memory_usage><processes>{listed}</processes></gpu>")


def answer(*cards):
    return f"<?xml version='1.0'?><nvidia_smi_log>{''.join(cards)}</nvidia_smi_log>"


FULL = answer(card(110, (12, "desktop", "142 MiB"), (34, "/store/emulator/qemu-headless --name phone", "5593 MiB"),
                   (56, "hidden", "N/A")))
ROOM = answer(card(6000))


class GraphicsRoom(unittest.TestCase):
    def wait(self, *answers):
        """Gives the answers in turn, the last one for good, with a clock that only the waiting moves."""
        clock, left, said = [0.0], list(answers), io.StringIO()

        def ask():
            now = left.pop(0) if len(left) > 1 else left[0]
            if isinstance(now, Exception):
                raise now
            return now

        def sleep(seconds):
            clock[0] += seconds

        with mock.patch.object(graphics_room, "_ask", ask), mock.patch("time.monotonic", lambda: clock[0]), \
                mock.patch("time.sleep", sleep), contextlib.redirect_stderr(said):
            try:
                graphics_room.wait_for_room()
                code = None
            except SystemExit as ended:
                code = ended.code
        return code, clock[0], said.getvalue()

    def test_a_card_with_room_is_used_at_once(self):
        self.assertEqual((None, 0, ""), self.wait(ROOM))
        self.assertEqual((None, 0, ""), self.wait(answer(card(2048))))

    def test_a_full_card_is_named_with_its_largest_user_after_five_minutes(self):
        code, waited, said = self.wait(FULL)
        self.assertEqual((77, 300), (code, waited))
        self.assertIn("The graphics card is full: 110 of 8192 MiB are free, and a browser needs 2048. "
                      "The largest user is qemu-headless, process 34, with 5593 MiB.", said)
        self.assertNotIn("--name phone", said)

    def test_the_check_goes_on_when_room_comes(self):
        code, waited, said = self.wait(FULL, FULL, ROOM)
        self.assertEqual((None, 10), (code, waited))
        self.assertEqual(1, said.count("Waiting up to 5 minutes"))
        self.assertNotIn("is full", said)

    def test_a_card_nobody_is_named_for_is_still_called_full(self):
        code, _, said = self.wait(answer(card(5)))
        self.assertEqual(77, code)
        self.assertNotIn("largest user", said)

    def test_a_second_card_with_room_is_enough(self):
        self.assertIsNone(self.wait(answer(card(5), card(4000)))[0])

    def test_without_a_readable_answer_the_check_goes_on(self):
        for problem in (FileNotFoundError(), subprocess.CalledProcessError(9, "nvidia-smi"), subprocess.TimeoutExpired("nvidia-smi", 30),
                        "No devices were found", answer(), answer(card(5)).replace("5 MiB", "[N/A]")):
            with self.subTest(problem):
                self.assertEqual((None, 0, ""), self.wait(problem))


if __name__ == "__main__":
    unittest.main()
