"""WordPerch in the machine: put on by its own installer, with an administrator and, when the owner wants it, an address."""
import json
import secrets
import shlex
import subprocess
from urllib.parse import urlsplit

from .machine import Refused, private

COMMAND = "~/.local/bin/wordperch"
SETTINGS = "~/.local/share/wordperch/settings.env"
SESSION = "sitting-session"
LIST = "https://login.tailscale.com/admin/machines"
SOUNDS = ("bdfgklmnprstvz", "aeiou")


def password():
    """Four made-up words, about 60 bits: easy to type on a phone and with a remote."""
    return "-".join("".join(secrets.choice(SOUNDS[at % 2]) for at in range(5)) for _ in range(4))


class Server:
    def __init__(self, machine):
        self.machine, self.kept = machine, machine.folder / "private/sign-in.json"
        self.origin = f"http://127.0.0.1:{machine.facts['port']}"

    def asks(self, words, *expected, command=COMMAND):
        """What the installed manager answers. Only a status in [expected], or 0, is fine."""
        text = self.machine.run(f"{command} {words} --json 2>.said; echo $?", timeout=600)
        answer, status = text.splitlines()
        answer = json.loads(answer)
        if int(status) not in (0, *expected):
            raise Refused(f"`wordperch {words}` ended with {status}: {answer.get('problem', {}).get('message', answer)}")
        return answer.get("result") or answer

    def accounts(self):
        return json.loads(self.kept.read_text())

    def keep(self, **changes):
        private(self.kept, json.dumps(self.accounts() | changes if self.kept.exists() else changes, indent=1) + "\n")

    def call(self, method, path, body=None):
        """The same web call as the app's, made inside the machine. Secrets go through standard input.

        The first of them signs the administrator in, on a device that may open administration. That sign-in stays in
        the file SESSION of ada's home, so that approve and whoever fills the server can use it."""
        sent = "-d @- " if body is not None else ""
        text = self.machine.run(f"umask 077; curl -sSf -X {method} -b {SESSION} -c {SESSION} -H 'Content-Type: application/json' "
                                f"-H 'Origin: {self.origin}' {sent}{self.origin}/api/v2/{path}", stdin=json.dumps(body) if sent else None)
        return json.loads(text) if text.strip() else None

    def install(self, bundle, settings, name):
        machine, port = self.machine, self.machine.facts["port"]
        machine.send(bundle, "wordperch.tar")
        machine.run("tar -xf wordperch.tar wordperch")
        state = self.asks(f"setup --file wordperch.tar --unsigned --port {port} --books-later --no-wait", 8, command="./wordperch")
        if settings:
            lines = "".join(f"{one}\n" for one in settings)
            machine.run(f"umask 077; cat >> {SETTINGS} && {COMMAND} stop >/dev/null && {COMMAND} start >/dev/null", stdin=lines)
        self.owner(state["person"]["link"], name)
        machine.run("rm -f wordperch.tar wordperch .said")
        release = self.asks("status")["release"]
        machine.tell(build=release["build"], version=release["version"])

    def owner(self, link, name):
        """The person's part of the setup: opening the link and making an account."""
        given = password()
        self.call("POST", "setup/claim", {"code": link.split("code=")[1], "name": name})
        invited = self.call("POST", "admin/account-invitations", {"username": name})
        self.call("POST", "auth/enroll", {"username": name, "password": given, "invitation": invited["code"]})
        self.call("POST", "admin/link", {"password": given, "deviceSecret": False})
        self.keep(address=self.origin, phone=None, accounts={"owner": {"username": name, "password": given}})
        if not self.asks("setup", 8)["finished"]:
            raise Refused("the setup isn't finished.")

    def approve(self):
        """Lets the owner's phone open administration, as their other device would. Gives the names of what it let in."""
        asking = self.call("GET", "me/admin/requests")["requests"]
        given = self.accounts()["accounts"]["owner"]["password"]
        for one in asking:
            self.call("POST", f"me/admin/requests/{one['id']}", {"decision": "approve", "password": given})
        return [one.get("device") or one["kind"] for one in asking]

    def engine(self):
        """What WordPerch says about the sandbox for AI programs."""
        found = self.asks("doctor", 1, 2, 3, 4, 5, 6, 7, 8, 9)["findings"]
        return next(one for one in found if one["check"] == "sandbox")

    def connect(self, say):
        """Turns the secure address on and passes on each of Tailscale's links. A person opens them."""
        words = f"{COMMAND} setup --tailscale my-devices --json"
        with subprocess.Popen([*self.machine.ssh("ada"), words], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                              stderr=subprocess.PIPE, text=True) as asking:
            for line in asking.stderr:
                try:
                    person = json.loads(line).get("person")
                except ValueError:
                    continue
                if person:
                    # From here on the owner may agree at any moment, even if this command is gone by then.
                    self.machine.tell(connected=True)
                    say(person)
            answer = json.loads(asking.stdout.read() or "{}")
        state = answer.get("result") or {}
        if not str(state.get("address", "")).startswith("https://"):
            raise Refused(f"there is no secure address yet: {json.dumps(answer.get('problem') or state.get('notes') or state)}")
        address = "https://" + urlsplit(state["address"]).netloc
        self.keep(phone=address)
        return address

    def disconnect(self):
        """Signs the server out of the owner's tailnet. Tailscale goes on listing it until the owner removes it there."""
        state = self.asks("setup --tailscale off --no-wait", 8)
        self.machine.tell(connected=False)
        self.keep(phone=None)
        return state

    def run(self, words):
        """One word is a line for the shell, more are a program and its arguments."""
        line = words[0] if len(words) == 1 else shlex.join(words)
        return subprocess.run([*self.machine.ssh("ada"), line], check=False).returncode
