"""Installs with the one-line command and updates from a page of releases, on a clean machine (#347).

tests/integration/server_manager.py runs this in each of its virtual machines. The page is made by tools/release/release,
signed with a key made for this run, and served inside the machine, which has no way to the internet. It writes down
every request, so the check at the end sees all that an installation and its update checks send.
"""
from importlib.machinery import SourceFileLoader
from importlib.util import module_from_spec, spec_from_loader
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
from types import SimpleNamespace

import server_requests

ROOT = Path(__file__).resolve().parents[2]
HOST = "127.0.0.1:8790"
ADDRESS = f"http://{HOST}/downloads/"
SERVER = """
import http.server, json
class Page(http.server.SimpleHTTPRequestHandler):
    def do_GET(self):
        with open("/home/ada/heard.jsonl", "a") as heard:
            heard.write(json.dumps([self.requestline, sorted(f"{name.lower()}: {value}" for name, value in self.headers.items())]) + "\\n")
        super().do_GET()
    def log_message(self, *_):
        pass
http.server.ThreadingHTTPServer(("127.0.0.1", 8790), lambda *args: Page(*args, directory="/home/ada/page")).serve_forever()
"""
PLAIN = ["accept-encoding: identity", "accept: */*", f"host: {HOST}"]
LIST = ["/downloads/releases.json", "/downloads/releases.json.sigstore"]


def releaser():
    loader = SourceFileLoader("wordperch_release", str(ROOT / "tools/release/release"))
    module = module_from_spec(spec_from_loader(loader.name, loader))
    loader.exec_module(module)
    module.SYSTEMS = ["x86_64"]
    return module


class Page:
    """The folder a release's files are uploaded to, on this computer and inside the machine."""

    def __init__(self, machine, work):
        self.machine, self.work, self.tool = machine, work, releaser()
        self.key, self.public = work / "key.pem", work / "key.pub"
        plain = subprocess.run(["openssl", "ecparam", "-name", "prime256v1", "-genkey", "-noout"], check=True, capture_output=True).stdout
        subprocess.run(["openssl", "ec", "-aes256", "-passout", "pass:a test phrase", "-out", self.key],
                       input=plain, check=True, capture_output=True)
        self.tool.getpass = lambda _: "a test phrase"
        self.tool.unlock(self.key)
        self.public.write_text(self.tool.public_half(self.key))
        self.before = self.manager = None
        self.count = 0
        machine.send(self.public, "key.pub")
        machine.run("rm -rf page heard.jsonl; mkdir page; cat > page.py", stdin=SERVER)
        machine.run("systemd-run --user --unit wordperch-page -q python3 page.py")
        machine.run(f"for i in $(seq 50); do curl -s -o /dev/null http://{HOST}/ && break; sleep .2; done; rm -f heard.jsonl")

    def publishes(self, bundle=None, blocked=()):
        self.count += 1
        folder = self.work / f"release-{self.count}"
        (folder / "unsigned").mkdir(parents=True)
        if bundle:
            version, build = (json.loads(self.tool.member(bundle, "manifest.json"))[name] for name in ("version", "build"))
            shutil.copy(bundle, folder / "unsigned" / f"wordperch-{version}-{build}-linux-x86_64.tar")
            if not self.manager:
                self.manager = self.work / "wordperch"
                self.manager.write_bytes(self.tool.member(bundle, "wordperch"))
                self.manager.chmod(0o755)
        withdrawn = folder / "blocked.json"
        withdrawn.write_text(json.dumps(list(blocked)))
        self.tool.sign(SimpleNamespace(folder=folder, key=self.key, before=self.before, first=not self.before,
                                       manager=self.manager, blocked=withdrawn))
        self.before = folder / "downloads/releases.json"
        shutil.rmtree(folder / "unsigned")
        packed = folder / "page.tar"
        subprocess.run(["tar", "-cf", packed, "-C", folder, "--exclude=page.tar", "--exclude=blocked.json", "."], check=True)
        self.machine.send(packed, "page.tar")
        self.machine.run("tar -xf page.tar -C page && rm page.tar")
        packed.unlink()

    def heard(self):
        """What the page was asked since the last time, as paths. Everything must be a plain download."""
        lines = self.machine.run("cat heard.jsonl 2>/dev/null; rm -f heard.jsonl").splitlines()
        paths = []
        for line, headers in map(json.loads, lines):
            method, path, _ = line.split(" ")
            by_script = path.endswith(("/install.sh", "/wordperch-linux-x86_64"))
            assert method == "GET" and (by_script or headers == PLAIN), (line, headers)
            paths.append(path)
        return paths


def check(machine, wp, files, sign_in):
    with tempfile.TemporaryDirectory(prefix="wordperch-347-") as work:
        page = Page(machine, Path(work))
        one, two = files["one"][1], files["two"][1]
        page.publishes(files["one"][0])
        page.publishes()

        script = f"curl -fsSL {ADDRESS}install.sh | WORDPERCH_RELEASES={ADDRESS} sh -s --"
        text = machine.run("cp page/downloads/wordperch-linux-x86_64 kept && printf x >> page/downloads/wordperch-linux-x86_64 && "
                           f"{script} --key key.pub 2>&1; mv kept page/downloads/wordperch-linux-x86_64")
        assert "isn't the program this script names" in text, text
        machine.run("test ! -e ~/.local/share/wordperch")
        page.heard()

        text = machine.run(f"{script} --key key.pub --books-later --json --no-wait 2>progress.txt; echo $?", timeout=400)
        answer = json.loads(text.splitlines()[0])
        assert {"part": "server", "state": "done"}.items() <= answer["result"]["parts"][0].items(), answer
        wp.command = "~/.local/bin/wordperch"
        sign_in()
        wp.healthy(one, 40)
        assert wp.status()["release"].get("localBuild") is not True
        bundle = page_path(machine, one)
        assert page.heard() == ["/downloads/install.sh", "/downloads/wordperch-linux-x86_64", *LIST, bundle]

        assert "newer" not in wp.ask("updates") or wp.ask("updates")["newer"] is None
        page.heard()
        page.publishes(files["two"][0])
        offer = wp.ask("updates")
        assert offer["newer"]["build"] == two, offer
        assert page.heard() == LIST

        page.publishes(blocked=[{"version": offer["newer"]["version"], "build": two, "why": "It loses the place."}])
        assert wp.ask("updates")["newer"] is None
        name = f"{offer['newer']['version']}-{two}"
        assert wp.ask(f"update --version {name}", expected=3)["code"] == "version_blocked"
        machine.run(f"cp page{page_path(machine, two)} taken.tar")
        assert wp.ask("update --file taken.tar", expected=3)["code"] == "version_blocked"
        wp.healthy(one, 40)

        page.publishes()
        assert wp.ask("updates")["newer"]["build"] == two
        page.heard()
        assert server_requests.ask(machine)["newer"], "the app doesn't offer it"
        begun = server_requests.begins(machine)
        server_requests.follow(machine, begun, "done")
        wp.healthy(two, 40)
        asked = page.heard()
        assert asked[-1] == page_path(machine, two) and set(asked[:-1]) == set(LIST), asked
        machine.run("test -z \"$(ls ~/.local/share/wordperch/downloads/*.tar 2>/dev/null)\"")

        name = f"{offer['newer']['version']}-{one}"
        assert wp.ask(f"update --version {name}", expected=3)["code"] == "bundle_older"
        wp.ask("updates --by-hand")
        page.heard()
        wp.ask("updates")
        assert page.heard() == []
        wp.ask("uninstall --delete-data --confirm wordperch")
        machine.run("systemctl --user stop wordperch-page; rm -rf page page.py taken.tar key.pub cookies")


def page_path(machine, build):
    return machine.run(f"cd page && ls -d v*/wordperch-*-{build}-linux-x86_64.tar").strip().join(["/", ""])
