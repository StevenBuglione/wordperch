"""Breaks an installed server on a real system and mends it with what `wordperch doctor` prints (#344).

tests/integration/server_manager.py runs this in each of its virtual machines.
"""
import json
import time

FOLDER = "/home/ada/.local/share/wordperch"
SERVICE = "wordperch.service"
UNIT = "~/.config/systemd/user/" + SERVICE


def diagnose(machine, wp, fix=False):
    text = machine.run(f"{wp.command} doctor {'--fix' if fix else ''} --json 2>progress.txt; echo $?", timeout=900)
    answer, status = text.splitlines()
    checkup = json.loads(answer)["result"]
    assert int(status) == (0 if checkup["healthy"] else 8), text
    return checkup


def problems(checkup):
    # clock.wasm is this test's own file and no plugin. Doctor says so once the server has looked at it.
    return {found["problem"]["code"]: found for found in checkup["findings"]
            if found["problem"] and found["condition"] != "fixed" and not found["message"].startswith("clock.wasm")}


def crashed(machine):
    machine.run(f"for i in 1 2 3 4 5 6 7 8; do systemctl --user is-failed -q {SERVICE} && exit 0; "
                f"systemctl --user kill -s KILL {SERVICE}; sleep 7; done; systemctl --user is-failed -q {SERVICE}")


def mends(machine, wp, usual, code, plant):
    if callable(plant):
        plant(machine)
    else:
        machine.run(plant)
    found = problems(diagnose(machine, wp))
    assert code in found, (code, sorted(found))
    after = diagnose(machine, wp, fix=True)
    left = problems(after)
    assert set(left) == usual, (code, sorted(left))
    assert any(found["condition"] == "fixed" for found in after["findings"]), after
    print(f"{machine.system}: doctor mended {code}", flush=True)


def starts_with_computer(machine, wp, usual):
    machine.run("loginctl disable-linger ada && sleep 15", user="root")
    found = problems(diagnose(machine, wp))
    assert "not_with_computer" in found, sorted(found)
    left = problems(diagnose(machine, wp, fix=True))
    if "not_with_computer" in left:
        problem = left["not_with_computer"]["problem"]
        assert problem["needsPerson"], problem
        machine.run(problem["fix"].replace("sudo ", "").replace("$USER", "ada") + " && sync", user="root")
        print(f"{machine.system}: doctor handed starting with the computer to an administrator", flush=True)
    left = problems(diagnose(machine, wp, fix=True))
    assert set(left) == usual, left


def another_port(machine, wp, usual):
    machine.run(f"systemctl --user stop {SERVICE} && systemd-run --user --quiet --collect --unit=squatter "
                "python3 -m http.server --bind 127.0.0.1 8785 && sleep 1")
    problem = problems(diagnose(machine, wp))["port_in_use"]["problem"]
    machine.run(problem["fix"].replace("wordperch", wp.command, 1), timeout=400)
    status = wp.status()
    assert status["ready"] and ":8785" not in status["address"], status
    machine.run("systemctl --user stop squatter.service")
    wp.ask("start --port 8785")
    assert set(problems(diagnose(machine, wp))) == usual
    print(f"{machine.system}: doctor's command moved the server off a taken port", flush=True)


def damaged_program(machine, wp, usual):
    helper = f"{FOLDER}/current/bin/wordperch-content-helper"
    machine.run(f"cp -p {helper} helper.kept && chmod u+w {helper} && printf x >> {helper}")
    problem = problems(diagnose(machine, wp))["program_damaged"]["problem"]
    assert problem["details"]["files"] == ["bin/wordperch-content-helper"], problem
    machine.run(f"cp -p helper.kept {helper} && rm helper.kept")
    assert set(problems(diagnose(machine, wp))) == usual


def check(machine, wp, build):
    first = diagnose(machine, wp)
    usual = set(problems(first))
    print(f"{machine.system}: doctor knows", *sorted(usual), flush=True)
    sandbox = next(found for found in first["findings"] if found["check"] == "sandbox")
    print(f"{machine.system}: sandbox: {sandbox['message']}", flush=True)
    assert sandbox["condition"] == ("good" if wp.has_podman else "notice"), sandbox
    for code, plant in {
        "server_stopped": f"systemctl --user stop {SERVICE}",
        "service_missing": f"rm {UNIT} && systemctl --user daemon-reload",
        "key_refused": f"chmod 644 {FOLDER}/data/key.tink",
        "key_lost": f"rm {FOLDER}/data/key.tink",
        "server_not_ready": crashed,
    }.items():
        mends(machine, wp, usual, code, plant)
    another_port(machine, wp, usual)
    damaged_program(machine, wp, usual)
    starts_with_computer(machine, wp, usual)
    deadline = time.monotonic() + 60
    while not wp.status()["ready"]:
        assert time.monotonic() < deadline, wp.status()
        time.sleep(1)
    assert wp.status()["release"]["build"] == build
