#!/usr/bin/env python3
"""Run the frozen synthetic voice suite and tally redacted turn records.

  codex_voice_suite.py --offline [--flutter] every offline fault, no account or network
  codex_voice_suite.py --live A|B [--keep-signin]
                                            one approved live batch (uses plan allowance)
  codex_voice_suite.py --tally LOG...       recount saved lab output

Records hold classes, flags, timings and counters only. Keep raw logs private.
"""
from collections import Counter
from pathlib import Path
import json
import os
import statistics
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lab_state  # noqa: E402  Every lab refuses to run inside an automated test (#163).

ROOT = Path(__file__).resolve().parents[2]
LAB = ROOT / "tools/dev/codex_voice_lab.py"
SUITE = json.loads((ROOT / "tests/fixtures/voice-suite.json").read_text())


def records(lines):
    turns, batches = [], []
    for line in lines:
        if line.startswith("RESULT "):
            turns.append(json.loads(line[7:]))
        elif line.startswith("SUMMARY "):
            batches.append(json.loads(line[8:]))
    return turns, batches


def lab(*args):
    """Stream the lab's own progress lines and keep its records."""
    process = subprocess.Popen([sys.executable, "-I", str(LAB), *args], stdout=subprocess.PIPE, text=True)
    lines = []
    for line in process.stdout:
        print(line, end="", flush=True)
        lines.append(line.rstrip("\n"))
    return process.wait(), lines


def offline(*, flutter=False):
    cases = {case["id"]: case for case in SUITE["cases"]}
    failed = []
    for case in SUITE["cases"]:
        print("\n== %s (%s)" % (case["id"], case["offline"]), flush=True)
        code, lines = lab(case["offline"], *(["--flutter"] if flutter else []))
        turns, _ = records(lines)
        seen = turns[-1] if turns else {}
        ok = (code == 0 and seen.get("outcome") == "successful" and
              all(seen.get(k) == v for k, v in cases[case["id"]]["expect"].items()))
        if not ok:
            failed.append(case["id"])
        print("-> %s • exit %d • %s" % ("pass" if ok else "FAIL", code,
              " • ".join("%s %s" % (k, seen.get(k)) for k in ("recognition", "action", "feedback", "outcome"))))
    print("\nOffline suite: %d of %d cases passed%s" % (len(SUITE["cases"]) - len(failed), len(SUITE["cases"]),
          "" if not failed else " • failed " + ", ".join(failed)))
    return not failed


def tally(turns, batches):
    live = SUITE["live"]
    limits = live["latency_ms"]
    expected = {case["id"]: case["expect"] for case in SUITE["cases"]}
    count = Counter(turn["outcome"] for turn in turns)
    print("Turns %d • %s" % (len(turns), " • ".join("%s %d" % (k, count[k]) for k in SUITE["outcomes"])))
    for name in ("recognition", "action", "feedback"):
        print("%-11s %s" % (name, dict(Counter(turn[name] for turn in turns))))
    by_case = {}
    for turn in turns:
        by_case.setdefault(turn["case"], Counter())[turn["outcome"]] += 1
    for name, outcomes in by_case.items():
        print("  %-13s %s" % (name, dict(outcomes)))
    saves = [t for t in turns if expected[t["case"]]["action"] == "one"]
    spoken = [t for t in turns if t["case"] == "save"]
    quiet = [t for t in turns if expected[t["case"]]["action"] == "none"]
    timed = [t for t in saves if t["action"] == "one"]
    within = [t for t in timed if all((t["latency_ms"].get(k) or 0) <= limits[k] for k in limits)
              and t["latency_ms"].get("recognized") is not None]
    for key in limits:
        values = [t["latency_ms"][key] for t in turns if t["latency_ms"].get(key) is not None]
        if values:
            print("latency %-10s median %d ms • max %d ms • limit %d ms" %
                  (key, statistics.median(values), max(values), limits[key]))
    estimates = [int(t["estimate"]) for t in turns if str(t.get("estimate") or "").isdigit()]
    print("estimates %d of %d turns%s" % (len(estimates), len(turns),
          " • total %d millionths" % sum(estimates) if estimates else ""))
    gate = {
        "incorrect_writes": sum(t["action"] == "incorrect" for t in turns),
        "duplicate_writes": sum(t["action"] == "duplicate" for t in turns),
        "unverified_playback": count["incorrect"] - sum(t["action"] in ("incorrect", "duplicate") for t in turns),
        "no_write_cases_without_write": "%d of %d" % (sum(t["action"] == "none" for t in quiet), len(quiet)),
        "turns_stopped": "%d of %d" % (sum(t.get("stopped") is True for t in turns), len(turns)),
        "logouts_with_empty_account": "%d of %d" % (sum(b["logout"] for b in batches), len(batches)),
        "save_actions_verified": "%d of %d" % (len(timed), len(saves)),
        "spoken_saves_played": "%d of %d" % (sum(t["feedback"] == "played" for t in spoken), len(spoken)),
        "within_latency": "%d of %d" % (len(within), len(timed)),
        "exact_transcripts": "%d of %d" % (sum(t.get("exact") is True for t in turns),
                                            sum(t.get("recognition") != "none" for t in turns)),
    }
    for key, value in gate.items():
        print("%-29s %s • required %s" % (key, value, live["required"].get(key, "recorded")))
    for batch in batches:
        print("batch %s • %d of %d turns • stop %s • logout %s" %
              (batch["batch"], batch["turns"], batch["planned"], batch["stop"], batch["logout"]))
    return gate


if __name__ == "__main__":
    lab_state.start()
    if "--keep-signin" in sys.argv[1:]:
        # Reuse the developer's kept lab sign-in. See provider-lab.md.
        sys.argv.remove("--keep-signin")
        os.environ["WORDPERCH_LAB_KEEP_SIGNIN"] = "1"
    if sys.argv[1:] in (["--offline"], ["--offline", "--flutter"]):
        sys.exit(0 if offline(flutter="--flutter" in sys.argv) else 1)
    if len(sys.argv) == 3 and sys.argv[1] == "--live" and sys.argv[2] in SUITE["live"]["batches"]:
        code, lines = lab("--live-suite", sys.argv[2])
        print()
        tally(*records(lines))
        sys.exit(code)
    if len(sys.argv) > 2 and sys.argv[1] == "--tally":
        lines = [line.rstrip("\n") for name in sys.argv[2:] for line in Path(name).read_text().splitlines()]
        tally(*records(lines))
        sys.exit(0)
    sys.exit(__doc__)
