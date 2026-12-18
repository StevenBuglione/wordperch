"""Exercise gate selection in local Git repositories, without a builder or household."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest

ROOT = Path(__file__).resolve().parents[2]


class MainGateTests(unittest.TestCase):
    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        base = Path(scratch.name)
        self.source = base / "source"
        self.home = base / "cache" / "wordperch"
        self.gate = self.home / "main-gate"
        self.env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
        self.env.update(XDG_CACHE_HOME=str(base / "cache"),
                        GIT_AUTHOR_NAME="Fixture", GIT_AUTHOR_EMAIL="fixture@example.test",
                        GIT_COMMITTER_NAME="Fixture", GIT_COMMITTER_EMAIL="fixture@example.test")
        for path in (self.source, self.gate):
            path.mkdir(parents=True)
            self.git(path, "init", "--quiet", "--initial-branch=main")
            self.git(path, "remote", "add", "origin", str(self.source))
        self.write("apps/flutter/pubspec.lock", "fixture")
        self.write("tools/dev/flutter-gate", (ROOT / "tools/dev/flutter-gate").read_text())
        self.write("tools/dev/remote", """#!/usr/bin/env bash
set -eu
[[ "$*" == 'run fixture -- '* ]]
shift 3
echo "$*" >>../commands
case "${SIMULATE:-}" in
  truncated) echo "BUILD SUCCESSFUL"; exit 0 ;;
  retry*)
    if [[ "$*" != *-Pkotlin.incremental=false* ]]; then
      echo 'WordPerch Flutter checks passed'
      echo 'Incremental compilation failed'
      exit 1
    fi
    if [[ $SIMULATE == retry-empty ]]; then exit 0; fi ;;
esac
exec "$@"
""")
        self.write("tools/dev/gradlew", """#!/usr/bin/env bash
if [[ ${SIMULATE:-} != gradle-empty ]]; then echo 'BUILD SUCCESSFUL in 1s'; fi
""")
        # The Rust checks and the conformance suite (tools/dev/rust-gate [conformance]).
        self.write("tools/dev/rust-gate", """#!/usr/bin/env bash
set -eu
echo "rust${1:+-$1}" >>../steps
if [[ ${SIMULATE:-} == rust${1:+-$1} ]]; then exit 1; fi
""")
        for stage, output in (("review", ""), ("reader", "reader/main.dart.js"), ("native", "native/android/reader.apk")):
            self.write("tools/dev/flutter-" + stage, f"""#!/usr/bin/env bash
set -eu
echo '{stage}' >>../steps
if [[ ${{SIMULATE:-}} == {stage} ]]; then exit 1; fi
if [[ -n '{output}' && ${{SIMULATE:-}} != missing-{stage} ]]; then
  file='apps/flutter/build/{output}'
  mkdir -p "$(dirname "$file")"
  echo fixture >"$file"
fi
""")

    def git(self, folder, *args):
        return subprocess.check_output(["git", *args], cwd=folder, env=self.env, text=True).strip()

    def write(self, relative, contents):
        path = self.source / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(contents)
        if relative.startswith("tools/"):
            path.chmod(0o755)

    def verify(self, mode="", expected="PASS"):
        self.git(self.source, "add", ".")
        self.git(self.source, "commit", "--quiet", "--allow-empty", "-m", "test: gate fixture")
        revision = self.git(self.source, "rev-parse", "HEAD")
        subprocess.run([ROOT / "tools/dev/main-gate", "--once", "fixture"], check=True,
                       cwd=self.source, env=dict(self.env, SIMULATE=mode), timeout=20)
        line = (self.home / "main-gate.log").read_text().splitlines()[-1]
        self.assertEqual([expected, revision], line.split()[:2], mode)

    def test_tracked_client_selects_checks_even_with_a_stale_builder(self):
        legacy = "apps/web-kmp/build.gradle.kts"
        self.write(legacy, "fixture")
        self.verify()
        (self.source / legacy).unlink()
        self.verify()
        # A builder might retain the old directory even on the next run.
        stale = self.gate / legacy
        stale.parent.mkdir(parents=True, exist_ok=True)
        stale.write_text("old checkout")
        self.verify()
        self.assertEqual((self.home / "commands").read_text().splitlines(),
                         ["tools/dev/gradlew --continue check :apps:web-kmp:verifyWebDistribution "
                          ":apps:android:assembleDebug", "tools/dev/flutter-gate", "tools/dev/flutter-gate"])
        # flutter-gate runs its checks as parallel lanes, so each run's steps come in any order.
        steps = (self.home / "steps").read_text().splitlines()
        run = sorted(["rust-conformance-build", "rust-check", "rust-ship", "review", "native", "reader",
                      "rust-conformance-run"])
        self.assertEqual([sorted(steps[:len(run)]), sorted(steps[len(run):])], [run, run])

    def test_failed_or_missing_client_checks_cannot_reuse_gradle_success(self):
        for failure in ("truncated", "rust-check", "rust-conformance-run", "review", "reader", "native",
                        "missing-reader", "missing-native"):
            with self.subTest(failure=failure):
                self.verify(failure, "FAIL")

    def test_a_previous_build_cannot_supply_the_artifacts(self):
        self.verify()
        self.verify("missing-reader", "FAIL")
        self.verify("missing-native", "FAIL")

    def test_retry_requires_fresh_evidence(self):
        self.verify("retry")
        self.verify("retry-empty", "FAIL")
        self.assertEqual((self.home / "commands").read_text().splitlines(),
                         ["tools/dev/flutter-gate", "tools/dev/flutter-gate -Pkotlin.incremental=false"] * 2)
