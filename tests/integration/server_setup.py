"""Takes a clean computer to a server with an owner and books, the way a script or an agent does it (#344).

tests/integration/server_manager.py runs this last in each of its virtual machines. The person's part, opening the link
and making an account, goes through the same web calls as the app.
"""
import json
import subprocess
import time

ORIGIN = "http://127.0.0.1:8785"
API = ORIGIN + "/api/v2/"
PASSWORD = "Reading from the northern shore."


def setup(machine, wp, words, expected):
    text = machine.run(f"{wp.command} setup {words} --json 2>progress.txt; echo $?", timeout=400)
    answer, status = text.splitlines()
    assert int(status) == expected, text
    return json.loads(answer)["result"]


def parts(state):
    return {part["part"]: part["state"] for part in state["parts"]}


def post(machine, path, body):
    return machine.run(f"umask 077; curl -sSf -b jar -c jar -H 'Content-Type: application/json' -H 'Origin: {ORIGIN}' "
                       f"-d @- {API}{path}", stdin=json.dumps(body))


def person_opens(machine, link):
    code = link.split("#/setup?code=")[1]
    post(machine, "setup/claim", {"code": code, "name": "Ada"})
    invited = json.loads(post(machine, "admin/account-invitations", {"username": "ada"}))
    machine.run("cp jar owner")
    post(machine, "auth/enroll", {"username": "ada", "password": PASSWORD, "invitation": invited["code"]})


def check(machine, wp, book):
    machine.run("rm -f jar owner wordperch; mkdir -p Novels && tar -xf one.tar wordperch")
    machine.send(book, "Novels/orchard.epub")
    wp.command = "./wordperch"
    planned = setup(machine, wp, "--file one.tar --unsigned --dry-run", 0)
    assert parts(planned)["server"] == "planned", planned
    machine.run("test ! -e ~/.local/share/wordperch")

    begun = setup(machine, wp, "--file one.tar --unsigned --no-wait", 8)
    assert parts(begun) == {"server": "done", "address": "later", "books": "waiting", "owner": "waiting"}, begun
    (found,) = begun["shelves"]["folders"]
    assert found["folder"].endswith("/Novels") and found["books"] == 1, begun
    wp.command = "~/.local/bin/wordperch"
    shown = setup(machine, wp, "--books Novels --no-wait", 8)
    assert parts(shown)["books"] == "done" and shown["person"]["holdsCode"], shown

    waiting = subprocess.Popen([*machine.ssh("ada"), f"{wp.command} setup --json 2>waited.txt"],
                               stdout=subprocess.PIPE, text=True)
    time.sleep(5)
    assert waiting.poll() is None, "it didn't wait for the person"
    person_opens(machine, shown["person"]["link"])
    ended = json.loads(waiting.communicate(timeout=60)[0])["result"]
    assert waiting.returncode == 0 and ended["finished"] and not ended["person"], ended
    code = shown["person"]["link"].split("code=")[1]
    machine.run(f"! grep -rqF -- {code} waited.txt && ! journalctl --user --no-pager | grep -qF -- {code}")

    until = time.monotonic() + 120
    while wp.sql("SELECT count(*) FROM folder_entry")[0][0] != 1:
        assert time.monotonic() < until, "the server never found the book in the chosen folder"
        time.sleep(3)
    assert setup(machine, wp, "", 0)["finished"]
    assert wp.ask("uninstall --delete-data --confirm wordperch")["outcome"] == "uninstalled"
    machine.run("test -s Novels/orchard.epub")
