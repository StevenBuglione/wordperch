"""Where the live labs keep the owner's own lab profiles, and their shared refusal to run inside a test (#163).

Each provider's lab keeps one 0700 folder under ~/.local/state/wordperch/lab (or $XDG_STATE_HOME/wordperch/lab).
Automated tests never use a real account: sealed_tests.py and tools/dev/sealed-test set WORDPERCH_TEST=1. Under it a
lab's entry point refuses to start, and this lookup refuses any location outside the test's own sealed home or the
temporary directory. The Kotlin labs that shared this rule (shared/lab) were archived with the Kotlin server (#270).
"""
import os
from pathlib import Path
import tempfile

ROOT = Path(__file__).resolve().parents[2]
REFUSAL = "Live labs never run inside an automated test. Run them by hand, with the owner's approval."


def testing():
    return os.environ.get("WORDPERCH_TEST") == "1"


def _require(condition, message):
    if not condition:
        raise SystemExit(message)


def start():
    """The first call in every lab's entry point."""
    _require(not testing(), REFUSAL)


def root(require=_require):
    """The kept lab folder. `require` raises the calling lab's own error."""
    value = os.environ.get("XDG_STATE_HOME") or str(Path.home() / ".local/state")
    require(Path(value).is_absolute(), "XDG_STATE_HOME must be absolute")
    path = Path(os.path.normpath(Path(value) / "wordperch/lab"))
    require(not path.resolve().is_relative_to(ROOT), "The kept lab profiles must be outside the repository")
    if testing():
        sealed = [Path(os.path.normpath(p)) for p in (os.environ.get("WORDPERCH_TEST_HOME"), tempfile.gettempdir()) if p]
        require(any(path.resolve().is_relative_to(p.resolve()) for p in sealed), REFUSAL)
    return path


def profile(provider, require=_require):
    return root(require) / provider
