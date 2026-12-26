#!/usr/bin/env python3
"""What a reader's helpers cost on a library of 20,000 books.

    WORDPERCH_CONFORMANCE=... WORDPERCH_RUST_SERVER=... python3 tests/integration/helpers_large.py

Times Home before and after the reader keeps the three first helpers, then the pages that work out what a helper would
do, and lets the server run the ones that are due by itself. The library and its server are large_library.py's.
"""
import json
import sqlite3
import statistics
import sys
import time
from pathlib import Path

sys.path[:0] = [str(Path(__file__).parent), str(Path(__file__).resolve().parents[2] / "tools/dev")]
import sealed_tests  # noqa: E402,F401
from large_library import installed  # noqa: E402

ZONE = "America/New_York"
EXAMPLES = ("sunday-pick", "morning-line", "nearly-done")
# The budgets of docs/v2.0/platform/large-libraries.md. A preview is worked out like a page of the catalog, and half a
# second is the most the server may think about one while a reader waits.
BUDGET_MS = {"home": 300, "home_with_helpers": 300, "helpers": 300, "page": 300, "preview": 500, "press": 500}
RUN_MS = 1_000
MEMORY_MB = 60
PASSES = 40


def resident(process):
    status = Path(f"/proc/{process.pid}/status").read_text()
    return int(next(line for line in status.splitlines() if line.startswith("VmRSS")).split()[1]) / 1024


def timed(ask, passes=PASSES):
    ask(0)
    took = []
    for turn in range(1, passes + 1):
        begun = time.perf_counter()
        ask(turn)
        took.append((time.perf_counter() - begun) * 1000)
    took.sort()
    return {"p50": round(statistics.median(took), 1), "p95": round(took[int(len(took) * .95) - 1], 1)}


def main():
    with installed() as install:
        ask = lambda path, method="GET", body=None: install.wp.request(  # noqa: E731
            path, method=method, body=body, session=install.cookie, timeout=60)[0]
        database = install.folder / "db/wordperch.sqlite3"
        install.stay_fresh()
        install.settle()
        found = {"home": timed(lambda _: ask("home"))}
        before = resident(install.process)
        wanted = lambda example: dict(example=example, changes=[], zone=ZONE)  # noqa: E731
        found["preview"] = timed(lambda _: ask("me/helpers/preview", "POST", wanted("sunday-pick")))
        pages = []
        for nth, example in enumerate(EXAMPLES):
            preview = ask("me/helpers/preview", "POST", wanted(example))
            kept = {**wanted(example), "fingerprint": preview["fingerprint"],
                    "operationId": f"00000000-0000-4000-8000-00000000000{nth}"}
            pages.append(ask("me/helpers", "POST", kept)["id"])
        pick = f"me/helpers/{pages[0]}"
        press = lambda turn: ask(f"{pick}/press", "POST", dict(  # noqa: E731
            operationId=f"00000000-0000-4000-8000-1{turn:011d}", rule="pick"))
        found["press"] = timed(press, 30)
        found["page"] = timed(lambda _: ask(pick))
        found["helpers"] = timed(lambda _: ask("me/helpers"))
        found["home_with_helpers"] = timed(lambda _: ask("home"))
        with sqlite3.connect(database, timeout=30) as db:
            db.execute("UPDATE helper_due SET next_at=?1, look_at=?1", (int(time.time()) - 5,))
        begun = time.monotonic()
        while time.monotonic() - begun < 60:
            with sqlite3.connect(f"file:{database}?mode=ro", uri=True) as db:
                runs = db.execute("SELECT ended, took_ms FROM helper_run WHERE because='time'").fetchall()
            if len(runs) >= 2:
                break
            time.sleep(.5)
        grew = resident(install.process) - before
        slow = [f"{path}: {found[path]['p95']} ms, more than {most}" for path, most in BUDGET_MS.items()
                if found[path]["p95"] > most]
        slow += [f"a run took {took} ms, more than {RUN_MS}" for _, took in runs if took > RUN_MS]
        slow += [] if len(runs) == 2 else [f"{len(runs)} of 2 due helpers ran by themselves"]
        slow += [f"the server grew by {grew:.0f} MB, more than {MEMORY_MB}"] if grew > MEMORY_MB else []
        print(json.dumps({"paths": found, "runs": runs, "memory_mb": round(before), "grew_mb": round(grew)}, indent=2))
        for line in slow:
            print(f"helpers-large: {line}", file=sys.stderr)
        return 1 if slow else 0


if __name__ == "__main__":
    sys.exit(main())
