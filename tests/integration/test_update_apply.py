"""Verify opt-in update verification, BYO preservation, and automatic rollback on broken migration."""
import hashlib
import io
import json
from pathlib import Path
import sqlite3
import stat
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory
import unittest

ROOT = Path(__file__).resolve().parents[2]
UPDATER = ROOT / "ops/apply-v2-update"
COMMIT = "a" * 40


def make_bundle(path, manifest, extra=b""):
    with tarfile.open(path, "w:gz") as archive:
        raw = json.dumps(manifest).encode("utf-8")
        info = tarfile.TarInfo("wordperch/manifest.json")
        info.size = len(raw)
        archive.addfile(info, io.BytesIO(raw))
        if extra:
            ex = tarfile.TarInfo("wordperch/payload.bin")
            ex.size = len(extra)
            archive.addfile(ex, io.BytesIO(extra))
    return hashlib.sha256(path.read_bytes()).hexdigest()


def make_verifier(path, expected_signer="valid-signer"):
    path.write_text(
        f"""#!/bin/sh
set -eu
bundle="$1"
commit="$2"
att="$3"
grep -q '"{expected_signer}"' "$att"
grep -q "$commit" "$att"
""",
        encoding="utf-8",
    )
    path.chmod(stat.S_IRUSR | stat.S_IWUSR | stat.S_IXUSR)
    return path


class UpdateApplyTest(unittest.TestCase):
    def test_pinned_rejections_compatible_upgrade_and_automatic_rollback(self):
        with TemporaryDirectory(prefix="wordperch-updater-test-") as tmp:
            root = Path(tmp)
            verifier = make_verifier(root / "verify.sh")
            state_db = root / "state.sqlite3"
            byo_kavita_cfg = root / "external-kavita.json"
            byo_kavita_cfg.write_text('{"mode":"external","version":"0.9.1.4"}\n', encoding="utf-8")
            byo_before = hashlib.sha256(byo_kavita_cfg.read_bytes()).hexdigest()
            active_version_file = root / "active-version"
            active_version_file.write_text("2.0.0\n", encoding="utf-8")

            with sqlite3.connect(state_db) as db:
                db.execute("CREATE TABLE reading_checkpoint (id INTEGER PRIMARY KEY, word TEXT NOT NULL)")
                db.execute("INSERT INTO reading_checkpoint VALUES (1, 'harbor')")

            def make_release(name, arch="amd64", signer="valid-signer", upstream_only=False):
                bundle = root / f"{name}.tar.gz"
                sha = make_bundle(bundle, {
                    "architecture": arch,
                    "sourceCommit": COMMIT,
                    "upstreamOnly": upstream_only,
                }, extra=name.encode())
                att = root / f"{name}.sigstore.json"
                att.write_text(json.dumps({"signer": signer, "commit": COMMIT, "sha256": sha}), encoding="utf-8")
                return bundle, att, f"sha256:{sha}"

            b201, a201, d201 = make_release("v2.0.1")
            b202_up, a202_up, d202_up = make_release("v2.0.2-upstream", upstream_only=True)
            b203_bad_mig, a203_bad_mig, d203_bad_mig = make_release("v2.0.3-broken")
            b_arm, a_arm, d_arm = make_release("v2.0.4-arm64", arch="arm64")
            b_rogue, a_rogue, d_rogue = make_release("v2.0.5-rogue", signer="untrusted-signer")

            backup_cmd = f'mkdir -p "$WORDPERCH_UPDATE_SNAPSHOT" && cp "{state_db}" "$WORDPERCH_UPDATE_SNAPSHOT/state.sqlite3"'
            restore_cmd = f'cp "$WORDPERCH_UPDATE_SNAPSHOT/state.sqlite3" "{state_db}"'
            rollback_cmd = f'printf "%s\\n" "$WORDPERCH_UPDATE_FROM" > "{active_version_file}"'

            def run_update(installed, candidate, bundle, att, digest=None, apply_flag=True,
                           activate="true", health="true"):
                cmd = [
                    sys.executable, str(UPDATER),
                    "--installed", installed,
                    "--candidate-version", candidate,
                    "--bundle", str(bundle),
                    "--attestation", str(att),
                    "--source-commit", COMMIT,
                    "--arch", "amd64",
                    "--verifier", str(verifier),
                    "--backup-root", str(root / "backups"),
                    "--backup-cmd", backup_cmd,
                    "--activate-cmd", activate,
                    "--health-cmd", health,
                    "--restore-cmd", restore_cmd,
                    "--rollback-cmd", rollback_cmd,
                ]
                if digest:
                    cmd += ["--expected-digest", digest]
                if apply_flag:
                    cmd.append("--apply")
                proc = subprocess.run(cmd, capture_output=True, text=True, timeout=30)
                return proc.returncode, json.loads(proc.stdout)

            # 1. Opted-out install stays pinned.
            code, res = run_update("2.0.0", "2.0.1", b201, a201, d201, apply_flag=False)
            self.assertEqual(0, code)
            self.assertEqual("pinned", res["state"])

            # 2. Non-monotonic downgrade rejected.
            code, res = run_update("2.0.1", "2.0.0", b201, a201, d201)
            self.assertEqual(2, code)
            self.assertEqual("non_monotonic_version", res["reason"])

            # 3. Wrong architecture rejected.
            code, res = run_update("2.0.0", "2.0.4", b_arm, a_arm, d_arm)
            self.assertEqual(2, code)
            self.assertEqual("architecture_mismatch", res["reason"])

            # 4. Wrong signer rejected.
            code, res = run_update("2.0.0", "2.0.5", b_rogue, a_rogue, d_rogue)
            self.assertEqual(2, code)
            self.assertEqual("attestation_failed", res["reason"])

            # 5. Tampered bytes rejected.
            code, res = run_update("2.0.0", "2.0.1", b201, a201, "sha256:" + "0" * 64)
            self.assertEqual(2, code)
            self.assertEqual("digest_mismatch", res["reason"])

            # 6. Compatible upgrade applies cleanly and preserves BYO external Kavita.
            activate_ok = f'printf "%s\\n" "$WORDPERCH_UPDATE_TO" > "{active_version_file}"'
            code, res = run_update("2.0.0", "2.0.1", b201, a201, d201, activate=activate_ok)
            self.assertEqual(0, code)
            self.assertEqual("applied", res["state"])
            self.assertEqual("2.0.1", active_version_file.read_text().strip())
            self.assertEqual(byo_before, hashlib.sha256(byo_kavita_cfg.read_bytes()).hexdigest())

            # 7. Upstream-only security-fix candidate applies cleanly.
            code, res = run_update("2.0.1", "2.0.2", b202_up, a202_up, d202_up, activate=activate_ok)
            self.assertEqual(0, code)
            self.assertTrue(res["upstreamOnly"])
            self.assertEqual("2.0.2", active_version_file.read_text().strip())

            # 8. Deployment failing only AFTER mutating schema triggers automatic rollback.
            mutate_and_break = (
                f'python3 -c "import sqlite3; db=sqlite3.connect(\'{state_db}\'); '
                f'db.execute(\'UPDATE reading_checkpoint SET word=\\\"corrupted\\\" WHERE id=1\'); db.commit()" '
                f'&& printf "2.0.3\\n" > "{active_version_file}"'
            )
            health_check = f'test "$(cat "{active_version_file}")" != "2.0.3"'
            code, res = run_update("2.0.2", "2.0.3", b203_bad_mig, a203_bad_mig, d203_bad_mig,
                                   activate=mutate_and_break, health=health_check)
            self.assertEqual(1, code)
            self.assertEqual("rolled_back", res["state"])
            self.assertTrue(res["recovered"])
            self.assertEqual("2.0.2", active_version_file.read_text().strip())
            with sqlite3.connect(state_db) as db:
                self.assertEqual(("harbor",), db.execute("SELECT word FROM reading_checkpoint WHERE id=1").fetchone())


if __name__ == "__main__":
    unittest.main()
