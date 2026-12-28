"""One lane of the gate has processors of its own for a while (tools/dev/gate-processors)."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import importlib.machinery
import importlib.util
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest

HERE = Path(__file__).resolve().parent
LOADER = importlib.machinery.SourceFileLoader("gate_processors", str(HERE / "gate-processors"))
PROCESSORS = importlib.util.module_from_spec(importlib.util.spec_from_loader(LOADER.name, LOADER))
sys.dont_write_bytecode = True
LOADER.exec_module(PROCESSORS)
# A gate with two lanes. Each starts one process at once, and another when a line comes in.
GATE = """
lane() { ( sleep 60 & echo "$1 $BASHPID $!"; read -r _ <"$2"; sleep 60 & echo "$1-later $BASHPID $!"; wait ) & }
lane count "$1"; lane tests "$2"; wait
"""


class GateProcessors(unittest.TestCase):
    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.pipes = [os.path.join(scratch.name, name) for name in ("one", "two")]
        for pipe in self.pipes:
            os.mkfifo(pipe)
        self.gate = subprocess.Popen(["bash", "-c", GATE, "gate", *self.pipes], stdout=subprocess.PIPE, text=True)
        self.addCleanup(self.end)
        self.found = {}
        self.hear(2)

    def end(self):
        for process in PROCESSORS.below(self.gate.pid):
            try:
                os.kill(process, 15)
            except ProcessLookupError:
                pass
        self.gate.communicate(timeout=20)

    def hear(self, lines):
        for _ in range(lines):
            name, lane, child = self.gate.stdout.readline().split()
            self.found[name] = int(lane), int(child)

    def give(self, what):
        return subprocess.run([HERE / "gate-processors", what, str(self.gate.pid), str(self.found["count"][0])], text=True,
                              capture_output=True, check=True, timeout=30).stdout

    @unittest.skipUnless(len(PROCESSORS.cores()) >= PROCESSORS.LEAST, "needs twelve cores")
    def test_a_lane_has_its_own_until_they_are_shared_again(self):
        every = os.sched_getaffinity(0)
        self.assertIn("to itself", self.give("own"))
        for pipe in self.pipes:
            Path(pipe).write_text("\n")
        self.hear(2)
        own = os.sched_getaffinity(self.found["count"][0])
        others = os.sched_getaffinity(self.found["tests"][0])
        self.assertEqual((set(), every), (own & others, own | others))
        self.assertLess(len(own), len(others))
        for lane, has in (("count", own), ("count-later", own), ("tests", others), ("tests-later", others)):
            self.assertEqual(has, os.sched_getaffinity(self.found[lane][1]), lane)
        self.assertEqual(others, os.sched_getaffinity(self.gate.pid))
        self.assertIn("are shared", self.give("shared"))
        for _, child in self.found.values():
            self.assertEqual(every, os.sched_getaffinity(child))

    def test_a_small_machine_shares_everything(self):
        least, PROCESSORS.LEAST = PROCESSORS.LEAST, 10**6
        self.addCleanup(setattr, PROCESSORS, "LEAST", least)
        words, sys.argv = sys.argv, ["gate-processors", "own", str(self.gate.pid), str(self.found["count"][0])]
        self.addCleanup(setattr, sys, "argv", words)
        PROCESSORS.main()
        for _, child in self.found.values():
            self.assertEqual(os.sched_getaffinity(0), os.sched_getaffinity(child))


if __name__ == "__main__":
    unittest.main()
