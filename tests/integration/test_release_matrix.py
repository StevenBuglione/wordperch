import runpy
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

ROOT = Path(__file__).resolve().parents[2]
MODULE = runpy.run_path(str(ROOT / "ops/release-matrix"))


class ReleaseEvidenceTest(unittest.TestCase):
    def test_cli_requires_a_real_attestation_before_claiming_release_readiness(self):
        record = {"commit": "1" * 40, "artifact": "sha256:" + "a" * 64,
                  "checks": [{"gate": gate, "state": "passed", "evidence": "Fixture"} for gate in MODULE["GATES"]]}
        with TemporaryDirectory() as directory:
            path = Path(directory) / "evidence.json"
            path.write_text(json.dumps(record))
            command = [sys.executable, str(ROOT / "ops/release-matrix"), str(path)]
            result = subprocess.run(command, capture_output=True, text=True, check=False)
            self.assertEqual(1, result.returncode)
            self.assertFalse(json.loads(result.stdout)["attestationVerified"])
            bundle = path.with_name("bundle.tar.gz")
            bundle.write_bytes(b"synthetic fixture")
            result = subprocess.run([*command, str(bundle), str(path)], capture_output=True, text=True, check=False)
            self.assertEqual(2, result.returncode)
            self.assertIn("different artifact digest", result.stderr)

    def test_requires_artifact_and_every_mandatory_gate_without_exception(self):
        evaluate = MODULE["qualify"]
        primary = "sha256:" + "a" * 64
        record = {"commit": "1" * 40, "artifact": primary, "checks": [],
                  "artifacts": {"linux/amd64": primary, "linux/arm64": "sha256:" + "b" * 64}}
        self.assertFalse(evaluate(record)["ready"])
        record["checks"] = [
            {"gate": gate, "state": "passed", "evidence": "Synthetic evidence used by this test only"}
            for gate in MODULE["GATES"]
        ]
        self.assertTrue(evaluate(record)["ready"])
        self.assertFalse(evaluate({**record, "artifacts": {"linux/amd64": primary}})["ready"])
        with self.assertRaises(ValueError):
            evaluate({**record, "artifacts": {"linux/amd64": primary, "linux/arm64": primary}})
        for state in ("failed", "blocked", "outside_supported_matrix"):
            record["checks"][0]["state"] = state
            self.assertFalse(evaluate(record)["ready"])
        record["checks"].append(record["checks"][0])
        with self.assertRaises(ValueError):
            evaluate(record)
