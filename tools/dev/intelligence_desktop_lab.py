"""Run only sign-in checks in a private Wayland terminal. Never relay its input or output."""
import os
from pathlib import Path
import runpy
import socket
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lab_state  # noqa: E402  Every lab refuses to run inside an automated test (#163).


ROOT = Path(__file__).resolve().parents[2]
LAB = ROOT / "tools/dev/intelligence-lab"
HARNESS = Path(__file__).with_name("intelligence_harness_lab.py")
PROVIDERS = {"claude-console": "Claude Console", "antigravity": "Google Antigravity",
             "openrouter": "OpenRouter", "chatgpt": "ChatGPT"}
STAGES = {"starting", "ready", "skipped", "login", "catalog", "logged-out", "check-logout",
          "catalog-returned", "cleaned", "incomplete", "key-verified", "check-ended", "stopped"}


def validate(names):
    if not names or not set(names) <= PROVIDERS.keys() or len(names) != len(set(names)):
        raise ValueError("Choose each login once. No generation or pairing commands are accepted.")


def safe_status(message):
    # Both ends check the message. Do not include exception text, paths or subprocess output.
    fields = message.split()
    if not fields or fields[0] not in PROVIDERS:
        return False
    if len(fields) == 2:
        return fields[1] in STAGES
    return (len(fields) == 3 and fields[:2] == ["claude-console", "models"]
            and fields[2] in {str(n) for n in range(1, 101)})


def window(names, channel):
    validate(names)
    if not sys.stdin.isatty() or not sys.stdout.isatty():
        raise RuntimeError("Private terminal required.")
    for step, name in enumerate(names, 1):
        def report(stage, count=None):
            message = f"{name} {stage}" + (f" {count}" if count is not None else "")
            if not safe_status(message):
                raise ValueError("Unexpected stage.")
            channel.send(message.encode("ascii"))

        report("starting")
        print(f"\033[2J\033[3J\033[H\033[1mWordPerch     {step} of {len(names)}     {PROVIDERS[name]}\033[0m\n")
        print("Enter codes only in this window or on the provider’s sign-in page.")
        print("Only the check stage and model count can appear outside this window.")
        print("No book access or generation. Ctrl+C stops all checks.\n", flush=True)
        try:
            if name in ("claude-console", "antigravity"):
                print("To open a link in foot, press Ctrl+Shift+O and type its hint.\n", flush=True)
                runpy.run_path(str(HARNESS))["run_check"](name, report=report)
            else:
                report("ready")
                code = subprocess.run([str(LAB), name], cwd=ROOT).returncode
                if code < 0:
                    raise KeyboardInterrupt
                success = "key-verified" if name == "openrouter" else "check-ended"
                report({0: success, 2: "skipped"}.get(code, "incomplete"))
        except (KeyboardInterrupt, EOFError):
            report("stopped")
            return
        except Exception:
            report("incomplete")
            print("Check incomplete. Review connected apps at the provider before retrying.")
        if step < len(names):
            input("\nPress Enter for the next provider or Ctrl+C to stop.  ")
    input("\nChecks finished. Press Enter to close.  ")


def desktop(names):
    validate(names)
    # This channel carries only stage codes, even when a CLI prints a sign-in URL.
    with TemporaryDirectory(dir=os.environ["XDG_RUNTIME_DIR"]) as folder, socket.socket(
            socket.AF_UNIX, socket.SOCK_DGRAM) as status:
        address = str(Path(folder) / "events")
        status.bind(address)
        status.settimeout(0.3)
        with subprocess.Popen(["foot", "-d", "none", "-S", "-T", "WordPerch · Private sign-in",
                               "-a", "wordperch-signon", "-W", "110x36", "-D", str(ROOT),
                               sys.executable, "-I", str(Path(__file__).resolve()), "--window", address, *names],
                              stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                              stderr=subprocess.DEVNULL) as child:
            try:
                while True:
                    try:
                        message = status.recv(128).decode("ascii", errors="replace")
                    except TimeoutError:
                        if child.poll() is not None:
                            return child.returncode
                        continue
                    if safe_status(message):
                        print(" ".join(message.split()), flush=True)
            except KeyboardInterrupt:
                child.terminate()
                raise


if __name__ == "__main__":
    lab_state.start()
    os.umask(0o077)
    try:
        if sys.argv[1:2] == ["--window"]:
            with socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM) as events:
                events.connect(sys.argv[2])
                window(sys.argv[3:], events)
        else:
            sys.exit(desktop(sys.argv[1:]))
    except (OSError, KeyError, IndexError, EOFError, RuntimeError, ValueError, KeyboardInterrupt):
        sys.exit("Private sign-in stopped. Use a Wayland desktop with foot and choose login checks only.")
