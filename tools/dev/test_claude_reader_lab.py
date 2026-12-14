"""No Claude binary, account, network, container or build. Profile refusals, sign-out order, the engine socket."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
from pathlib import Path
from tempfile import TemporaryDirectory
import os
import runpy
from unittest.mock import patch
import unittest

lab = runpy.run_path(str(Path(__file__).with_name("claude_reader_lab.py")))
ROOT = Path(__file__).resolve().parents[2]


class KeptProfile(unittest.TestCase):
    def setUp(self):
        self.tmp = TemporaryDirectory()
        self.state = Path(self.tmp.name)
        self.env = patch.dict(os.environ, {"XDG_STATE_HOME": str(self.state)})
        self.env.start()
        self.profile = self.state / "wordperch/lab/claude"

    def tearDown(self):
        self.env.stop()
        self.tmp.cleanup()

    def test_profile_is_a_private_directory_outside_the_repository(self):
        self.assertEqual(self.profile, lab["kept_profile"]())
        self.assertEqual(0o700, self.profile.stat().st_mode & 0o777)
        self.profile.chmod(0o755)
        with self.assertRaisesRegex(SystemExit, "0700 directory"):
            lab["kept_profile"]()
        self.profile.rmdir()
        target = self.state / "elsewhere"
        target.mkdir(mode=0o700)
        self.profile.symlink_to(target)
        with self.assertRaisesRegex(SystemExit, "symlink"):
            lab["kept_profile"]()
        self.profile.unlink()
        self.profile.write_text("")
        with self.assertRaisesRegex(SystemExit, "0700 directory"):
            lab["kept_profile"]()
        with TemporaryDirectory(dir=ROOT) as inside, patch.dict(os.environ, {"XDG_STATE_HOME": inside}):
            with self.assertRaisesRegex(SystemExit, "outside the repository"):
                lab["kept_profile"]()
        with patch.dict(os.environ, {"XDG_STATE_HOME": "relative"}):
            with self.assertRaisesRegex(SystemExit, "absolute"):
                lab["kept_profile"]()

    def box(self):
        """Stands in for the sandbox: no engine, Go build or Nix store."""
        class Box:
            def __enter__(self): return self
            def __exit__(self, *_): pass
            def arguments(self): return ["podman.sock", "egress", "probe", "glibc", "trust"]
        return Box

    def test_sign_out_keeps_the_profile_unless_logout_and_lost_access_are_both_confirmed(self):
        lab["kept_profile"]()
        for outcomes, removed in [((0, 0), True), ((3, 0), False), ((0, 3), False)]:
            self.profile.mkdir(mode=0o700, exist_ok=True)
            calls = []

            def fake(mode, box, *extra, **options):
                calls.append(mode)
                return outcomes[len(calls) - 1]

            with patch.dict(lab["main"].__globals__, {"lab": fake, "Sandbox": self.box()}):
                if removed:
                    self.assertEqual(0, lab["main"](["--sign-out"]))
                else:
                    with self.assertRaises(SystemExit):
                        lab["main"](["--sign-out"])
            self.assertEqual(["sign-out", "lost-access"][:len(calls)], calls)
            self.assertEqual(not removed, self.profile.exists())

    def test_every_check_but_sign_in_needs_an_existing_profile(self):
        for mode in ("--status", "--explain", "--cancel", "--canary", "--sign-out"):
            with self.assertRaisesRegex(SystemExit, "Run --sign-in first"):
                lab["main"]([mode])
        self.assertFalse(self.profile.exists())

    def test_the_lab_never_forwards_anthropic_or_claude_variables(self):
        seen = {}

        commands = []

        def run(command, env, **options):
            seen.update(env)
            commands.append(command)
            return type("Done", (), {"returncode": 0, "stdout": ""})()

        lab["kept_profile"]()
        with patch.dict(os.environ, {"ANTHROPIC_API_KEY": "x", "CLAUDE_CONFIG_DIR": "/elsewhere", "CLAUDE_CODE_OAUTH_TOKEN": "y"}), \
                patch.dict(lab["lab"].__globals__, {"classpath": lambda: "cp", "java": lambda: "java", "binary": lambda: Path("/bin/true")}), \
                patch.object(lab["subprocess"], "run", run):
            lab["lab"]("status", self.box()())
        self.assertFalse([k for k in seen if k.startswith(("ANTHROPIC_", "CLAUDE_"))])
        # Every lab run names the sandbox: the engine socket, the locally built proxy and probe, glibc and trust store.
        self.assertEqual(["podman.sock", "egress", "probe", "glibc", "trust"], commands[0][-5:])

    def test_only_the_engines_own_sockets_are_used(self):
        with TemporaryDirectory() as runtime:
            with patch.dict(os.environ, {"XDG_RUNTIME_DIR": runtime, "WORDPERCH_CLAUDE_ENGINE": "docker"}):
                with self.assertRaisesRegex(SystemExit, "docker is required"):
                    lab["engine_socket"]()
            with patch.dict(os.environ, {"XDG_RUNTIME_DIR": runtime, "WORDPERCH_CLAUDE_ENGINE": "lxc"}):
                with self.assertRaisesRegex(SystemExit, "podman or docker"):
                    lab["engine_socket"]()
            # A plain file where the socket belongs is not an engine.
            (Path(runtime) / "podman").mkdir()
            (Path(runtime) / "podman/podman.sock").write_text("")
            with patch.dict(os.environ, {"XDG_RUNTIME_DIR": runtime}):
                with self.assertRaisesRegex(SystemExit, "podman is required"):
                    lab["engine_socket"]()


if __name__ == "__main__":
    unittest.main()
