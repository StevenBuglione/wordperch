"""Seals a Python test run away from the owner's real AI sign-ins (#163). Every test module imports it first.

On import it gives the process, and every program the tests start, a fresh temporary home and XDG folders, removes AI
provider keys, profile overrides and the desktop keyring's bus, and sets WORDPERCH_TEST=1 so the live labs refuse to
start (see lab_state.py). It also takes the speakers away (see silent.py). tools/dev/test_sealed_tests.py checks that every test module imports it before anything else.
There is deliberately no switch to turn it off: live labs run by hand, outside the tests.
"""
import atexit
import os
from pathlib import Path
import shutil
import tempfile

import silent  # noqa: F401  Nothing a test starts can make a sound.

# Variables that point a provider CLI at a profile, or carry a key or session, and the keyring's bus.
SEALED = {"CODEX_HOME", "CLAUDE_CONFIG_DIR", "GEMINI_CLI_HOME", "OPENCODE_CONFIG", "OPENCODE_CONFIG_DIR",
          "ANTHROPIC_API_KEY", "OPENAI_API_KEY", "OPENROUTER_API_KEY", "GEMINI_API_KEY", "GOOGLE_API_KEY",
          "DBUS_SESSION_BUS_ADDRESS"}
SUFFIXES = ("_API_KEY", "_AUTH_TOKEN", "_OAUTH_TOKEN", "_ACCESS_TOKEN")


def secret(name):
    return name in SEALED or name.endswith(SUFFIXES)


# A Unix socket's path has room for 107 characters, so the folder nix develop makes for itself inside TMPDIR is left out.
if Path(tempfile.gettempdir()).name.startswith("nix-shell."):
    tempfile.tempdir = os.environ["TMPDIR"] = str(Path(tempfile.gettempdir()).parent)
HOME = Path(tempfile.mkdtemp(prefix="wpt-")).resolve()
atexit.register(shutil.rmtree, HOME, ignore_errors=True)
FOLDERS = {"HOME": HOME, "XDG_CONFIG_HOME": HOME / ".config", "XDG_STATE_HOME": HOME / ".local/state",
           "XDG_DATA_HOME": HOME / ".local/share", "XDG_CACHE_HOME": HOME / ".cache", "XDG_RUNTIME_DIR": HOME / "run"}
for folder in FOLDERS.values():
    folder.mkdir(mode=0o700, parents=True, exist_ok=True)
for name in [name for name in os.environ if secret(name)]:
    del os.environ[name]
os.environ.update({name: str(folder) for name, folder in FOLDERS.items()})
os.environ.update(WORDPERCH_TEST="1", WORDPERCH_TEST_HOME=str(HOME),
                  WORDPERCH_CODEX_REVOKE="http://127.0.0.1:9/oauth/revoke")
