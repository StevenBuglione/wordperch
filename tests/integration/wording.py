"""The app's own words for the browser checks, by the key the app uses for them.

A check that asks for WORDS.clientCloseBook keeps working when the button is renamed. When the app drops a key, the check
stops at that line, and tools/dev/test-files check says so before anything runs.
"""
from functools import cache
from pathlib import Path
import re
import runpy

CATALOG = Path(__file__).resolve().parents[2] / "tools/i18n/flutter_catalog.py"
LANGUAGES = {"en": "values", "es": "values-es"}
PLACE = re.compile(r"%\d+\$[ds]")


@cache
def catalog():
    return dict(runpy.run_path(str(CATALOG))["strings"]())


class Words:
    def __init__(self, language="en"):
        self._language = LANGUAGES[language]

    def __getattr__(self, key):
        """The words, or a pattern for the whole name where the app fills something in."""
        if key.startswith("_"):
            raise AttributeError(key)
        if key not in catalog():
            raise AttributeError(f"The app has no words called {key}.")
        words = catalog()[key][self._language]
        return pattern(words) if PLACE.search(words) else words


def pattern(words, *, whole=True):
    """A pattern for words the app fills in, or for a button whose name goes on after them."""
    known = ".+".join(re.escape(part) for part in PLACE.split(words))
    return re.compile(f"^{known}$" if whole else f"^{known}", re.DOTALL)


WORDS = Words()
