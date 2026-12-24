"""Turns the secure address on, off and on again on real systemd, on a computer without the internet (#345).

tests/integration/server_manager.py runs this last in each of its virtual machines. The machine has no way out, so the
program that makes the address never reaches Tailscale. That is the case this checks: the program runs under its real
unit, says that Tailscale doesn't answer, and the server on this computer keeps working. No account is used.
"""
import json
import time

FOLDER = "/home/ada/.local/share/wordperch"
HOLDER = "wordperch-address.service"
WATCH = "wordperch-address.path"
READY = "curl -sf http://127.0.0.1:8785/health/ready"


def shown(machine, unit, *names):
    text = machine.run(f"systemctl --user show {unit} -p {','.join(names)}")
    return dict(line.split("=", 1) for line in text.splitlines())


def until(machine, unit, state, seconds=60):
    deadline = time.monotonic() + seconds
    while (found := shown(machine, unit, "ActiveState")["ActiveState"]) != state:
        assert time.monotonic() < deadline, f"{unit} is {found}, not {state}"
        time.sleep(1)


def setup(machine, wp, words):
    text = machine.run(f"{wp.command} setup {words} --no-wait --json 2>progress.txt; echo $?", timeout=400)
    answer, status = text.splitlines()
    assert int(status) == 8, text
    return json.loads(answer)["result"]


def address_part(state):
    return {part["part"]: part["state"] for part in state["parts"]}["address"]


def turned_on(machine, wp, words=""):
    state = setup(machine, wp, f"{words} --tailscale my-devices")
    assert address_part(state) == "later", state
    assert state["address"].startswith("http://127.0.0.1"), state
    assert any("Tailscale" in note["message"] and "this computer" in note["message"] for note in state["notes"]), state
    machine.run(READY)
    until(machine, HOLDER, "active")


def confined(machine):
    """The program runs without the person's environment, new rights or free system calls, and nothing it needs is refused."""
    unit = shown(machine, HOLDER, "MainPID", "NRestarts", "ControlGroup")
    assert unit["NRestarts"] == "0", unit
    process = f"/proc/{unit['MainPID']}"
    assert machine.run(f"readlink {process}/exe").strip().endswith("/libexec/wordperch/wordperch-address")
    variables = machine.run(f"tr '\\0' '\\n' < {process}/environ").splitlines()
    given = dict(line.split("=", 1) for line in variables)
    assert set(given) == {"PATH", "SSL_CERT_FILE", "WORDPERCH_ADDRESS_DIR"} and not given["PATH"], given
    machine.run(f"test -s '{given['SSL_CERT_FILE']}'")
    status = machine.run(f"cat {process}/status")
    assert "NoNewPrivs:\t1" in status and "Seccomp:\t2" in status, status
    listening = machine.run(f"ss -Hltnp | grep pid={unit['MainPID']}, || true")
    assert not listening, f"it listens on this computer: {listening}"
    private = machine.run(f"find {FOLDER}/data/address {FOLDER}/address -maxdepth 0 -printf '%m\\n' 2>/dev/null || true")
    assert set(private.split()) == {"700"}, private


def check(machine, wp):
    machine.run("rm -f wordperch && tar -xf one.tar wordperch")
    wp.command = "./wordperch"
    turned_on(machine, wp, "--file one.tar --unsigned")
    wp.command = "~/.local/bin/wordperch"
    confined(machine)
    problem = [found for found in wp.ask("doctor", expected=None)["findings"] if found["check"] == "address"]
    assert problem and problem[0]["problem"]["code"] == "tailscale_unreachable", problem

    wp.ask("stop")
    until(machine, HOLDER, "inactive")
    assert shown(machine, WATCH, "ActiveState")["ActiveState"] == "inactive"
    wp.ask("start")
    until(machine, HOLDER, "active")

    before = shown(machine, HOLDER, "MainPID")["MainPID"]
    machine.run(f"kill -KILL {before}")
    until(machine, HOLDER, "active")
    assert shown(machine, HOLDER, "MainPID")["MainPID"] != before
    machine.run(READY)

    assert wp.ask("update --file two.tar --unsigned")["outcome"] == "updated"
    until(machine, HOLDER, "active")
    machine.run(READY)
    assert wp.ask("rollback")["outcome"] == "wentBack"
    until(machine, HOLDER, "active")

    setup(machine, wp, "--tailscale off")
    until(machine, HOLDER, "inactive")
    machine.run(READY)
    machine.cut_power()
    wp.settle()
    assert shown(machine, HOLDER, "ActiveState")["ActiveState"] == "inactive", "it came back after it was turned off"

    turned_on(machine, wp)
    assert wp.ask("uninstall --delete-data --confirm wordperch", timeout=400)["outcome"] == "uninstalled"
    machine.run(f"test ! -e {FOLDER} && ! ls ~/.config/systemd/user | grep -q wordperch && ! pgrep -u ada -f [w]ordperch-address")
    wp.command = "./wordperch"
    assert wp.status()["installed"] is False
