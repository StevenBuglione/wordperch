"""Updates by itself at night, waits while someone reads, and refuses people who may not ask for an update (#346).

tests/integration/server_manager.py runs this with --nights-only in each of its virtual machines. People make accounts,
open a book and read through the same web calls as the app. The machine's own clock is moved to reach the night and to
let an admin's confirmation run out. The server looks a minute after it starts, so each night begins with a start.
"""
import json
import shlex
import time
from uuid import uuid4

import server_requests
from server_requests import ANSWERER, FOLDER, PAGE
from server_setup import API, ORIGIN, PASSWORD, person_opens

HOUR = 3600
LOOKS = 100


def call(machine, jar, method, path, body=None, headers=()):
    cookies = f"-b {jar} -c {jar}" if jar else ""
    more = " ".join(f"-H {shlex.quote(header)}" for header in headers)
    text = machine.run(f"umask 077; curl -s {cookies} -X {method} -H 'Origin: {ORIGIN}' "
                       f"-H 'Content-Type: application/json' {more} -w '\\n%{{http_code}}' -d @- {API}{path}",
                       stdin="" if body is None else json.dumps(body))
    answer, status = text.rsplit("\n", 1)
    return int(status), json.loads(answer) if answer.startswith(("{", "[")) else {}


def done(machine, jar, method, path, body=None, headers=()):
    status, answer = call(machine, jar, method, path, body, headers)
    assert 200 <= status < 300, (path, status, answer)
    return answer


def clock(machine, moment):
    machine.run(f"date -u -s @{moment} >/dev/null", user="root")


def night(machine, wp, midnight, reads=None):
    """A server that started at ten past one is asked nothing until two. `reads` is what happens in between."""
    clock(machine, midnight + HOUR + 600)
    wp.ask("stop")
    wp.ask("start")
    clock(machine, midnight + 2 * HOUR)
    if reads:
        reads()


def told(machine):
    return json.loads(machine.run(f"cat {FOLDER}/updates/state.json"))


def answered(machine):
    return machine.run(f"journalctl --user -u {ANSWERER} --no-pager | grep -c Starting || true").strip()


def ends(machine, state, seconds=240):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        change = told(machine).get("change")
        if change and change["phase"] == state:
            return change
        time.sleep(1)
    raise AssertionError(told(machine))


def people(machine, wp):
    """Ada is the admin, once with a confirmation and once only signed in. Bob is a reader."""
    begun = wp.ask("setup --books Novels --no-wait", expected=None)
    person_opens(machine, begun["person"]["link"])
    done(machine, "jar", "POST", "admin/link", {"password": PASSWORD, "deviceSecret": False})
    done(machine, "signed-in", "POST", "auth/wordperch", {"username": "ada", "password": PASSWORD})
    invited = done(machine, "jar", "POST", "admin/account-invitations", {"username": "bob"})
    done(machine, "bob", "POST", "auth/enroll",
         {"username": "bob", "password": PASSWORD, "invitation": invited["code"]})
    assert done(machine, "signed-in", "GET", "me/admin")["linked"]
    assert not done(machine, "bob", "GET", "me/admin")["linked"]


def refused(machine, wp, build, version, jars):
    before = answered(machine)
    for jar in jars:
        for method, path, body in (("POST", PAGE, {"version": version}), ("POST", f"{PAGE}/back", {"version": version}),
                                   ("PUT", f"{PAGE}/automatic", {"on": False})):
            status, answer = call(machine, jar, method, path, body)
            assert (status, answer["code"]) == (403, "owner_required"), (jar, path, status, answer)
    machine.run(f"test ! -e {FOLDER}/updates/request.json && test ! -e {FOLDER}/updates/automatic.json")
    assert answered(machine) == before, "a refused person woke the manager"
    assert wp.status()["release"]["build"] == build


def opens_book(machine, wp, jar="bob"):
    deadline = time.monotonic() + 120
    while not (books := done(machine, jar, "GET", "books")["books"]):
        assert time.monotonic() < deadline, "the server never found the book"
        time.sleep(2)
    return "editions/" + done(machine, jar, "POST", f"books/{books[0]['id']}/prepare", {})["editionId"]


def reads(machine, wp, edition):
    first = done(machine, "bob", "GET", f"{edition}/manifest")["blocks"][0]
    writer = done(machine, "bob", "POST", f"{edition}/read-ranges/writer",
                  {"href": first["href"], "offset": 0, "baseRevision": 0})
    time.sleep(8)
    done(machine, "bob", "POST", f"{edition}/read-ranges",
         {"epoch": writer["epoch"], "sequence": 1, "end": 40, "operationId": str(uuid4())})
    ago = int(machine.run("date +%s")) * 1000 - wp.sql("SELECT max(last_recorded_ms) FROM reading_evidence_writer")[0][0]
    assert abs(ago) < 60_000, ago


def check(machine, wp, files, book):
    one, two, broken = (files[name][1] for name in ("one", "two", "broken"))
    server_requests.sends(machine, files, ("one", "two", "broken"))
    machine.run("mkdir Novels")
    machine.send(book, "Novels/orchard.epub")
    midnight = int(machine.run("date -u -d 'tomorrow 00:00' +%s"))
    clock(machine, midnight - 2 * HOUR)
    machine.run("tar -xf signed-one.tar wordperch")
    wp.command = "./wordperch"
    wp.ask("install --file signed-one.tar --key key.pub")
    wp.command = "~/.local/bin/wordperch"
    people(machine, wp)
    edition = opens_book(machine, wp)
    machine.run("mv signed-two.tar new-versions/")
    assert wp.ask("updates --from new-versions")["newer"]["build"] == two
    version = done(machine, "jar", "GET", PAGE)["latest"]
    refused(machine, wp, one, version, ("bob", "signed-in", None))
    print(f"{machine.system}: a reader, an admin who hasn't confirmed and a stranger were refused", flush=True)

    asked = answered(machine)
    night(machine, wp, midnight, lambda: reads(machine, wp, edition))
    time.sleep(LOOKS)
    assert (answered(machine), told(machine).get("change")) == (asked, None), "it didn't wait for the reader"
    assert wp.status()["release"]["build"] == one
    print(f"{machine.system}: waited while someone read", flush=True)

    night(machine, wp, midnight + HOUR)
    change = ends(machine, "done")
    assert change["automatic"] and wp.settle()["release"]["build"] == two, change
    print(f"{machine.system}: updated by itself at night", flush=True)

    clock(machine, midnight + 12 * HOUR)
    refused(machine, wp, two, version, ("jar",))
    print(f"{machine.system}: an admin whose confirmation had run out was refused", flush=True)

    machine.run("mv signed-broken.tar new-versions/")
    assert wp.ask("updates")["newer"]["build"] == broken
    night(machine, wp, midnight + 24 * HOUR)
    change = ends(machine, "wentBack")
    assert change["automatic"] and change["problem"]["code"] == "rehearsal_failed", change
    assert wp.settle()["release"]["build"] == two
    done(machine, "jar", "POST", "me/admin/open", {"password": PASSWORD})
    deadline = time.monotonic() + 720
    while "update_failed" not in [alert["kind"] for alert in done(machine, "jar", "GET", "admin/alerts")["alerts"]]:
        assert time.monotonic() < deadline, "the admin was never told"
        time.sleep(5)
    done(machine, "bob", "GET", f"{edition}/manifest")
    print(f"{machine.system}: a version that failed at night left the old one running and told the admin", flush=True)
    wp.ask("uninstall --delete-data --confirm wordperch")
