import runpy
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[2]
MODULE = runpy.run_path(str(ROOT / "ops/release-matrix"))


class ReleaseEvidenceTest(unittest.TestCase):
    def test_requires_artifact_and_every_mandatory_gate_without_exception(self):
        evaluate = MODULE["qualify"]
        record = {"commit": "1" * 40, "artifact": "sha256:" + "a" * 64, "checks": []}
        self.assertFalse(evaluate(record)["ready"])
        record["checks"] = [
            {"gate": gate, "state": "passed", "evidence": "Synthetic evidence used by this test only"}
            for gate in MODULE["GATES"]
        ]
        self.assertTrue(evaluate(record)["ready"])
        self.assertFalse(evaluate({**record, "artifact": None})["ready"])
        for state in ("failed", "blocked", "outside_supported_matrix"):
            record["checks"][0]["state"] = state
            self.assertFalse(evaluate(record)["ready"])
        record["checks"].append(record["checks"][0])
        with self.assertRaises(ValueError):
            evaluate(record)
