"""The household after WordPerch's own manager took the server over (docs/v2.0/platform/server-takeover.md).

tools/release/household loads this and hands it its own functions. While the manager's record names this household,
one `household update` still does everything: it builds a bundle from main, gives it to the manager, which tries it,
backs up and switches, and then updates the iPhone. `household prepare` makes the same bundle and iPhone app ahead of
time and installs nothing. Without that record nothing here changes what the tool does.
"""
from contextlib import contextmanager
import fcntl
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import subprocess
import tarfile
import tempfile
import time

AI_NAMES = re.compile(r"WORDPERCH_(AI_PROVIDERS|CLAUDE_|CODEX_|OPENCODE_|OPENROUTER_)")
KEPT_BUNDLES = 3
OLD_ONLY = {
    "promote": "`household update` builds and installs in one go",
    "rehearse": "the manager tries every update on a copy by itself",
    "ship": "use `household update`, then `household push-tv`",
    "build": "use `household update --dry-run` to see what would be built",
    "patch-web": "the browser files come with each bundle",
    "rollback": "run `wordperch rollback`",
    "restore": "restore a backup in the app under Server, or run `wordperch takeover --go-back`",
    "backup": "run `wordperch backup now`",
    "daily": "the new server makes its own backup every night",
}


def root():
    """The manager's folder: the same one the `wordperch` command uses."""
    data = Path(os.environ.get("XDG_DATA_HOME") or Path.home() / ".local/share")
    return Path(os.environ.get("WORDPERCH_MANAGED_HOME") or data / "wordperch")


def command():
    """The manager's own program. It hands `admin` commands to the server with the installation's settings."""
    return root() / "manager/current/wordperch-manager"


def record(home):
    """The manager's record when it runs this household's server, or None."""
    try:
        found = json.loads((root() / "installation.json").read_text())
    except (OSError, ValueError):
        return None
    took = found.get("tookOver") if found.get("complete") else None
    return found if took and Path(took["old"]["folder"]) == home else None


def taken(home):
    return record(home) is not None


def refusal(action):
    if why := OLD_ONLY.get(action):
        return f"WordPerch's own manager runs this server now, so `household {action}` does nothing: {why}."
    return None


class Managed:
    def __init__(self, tool):
        self.tool = tool
        self.home = tool["HOME"]
        self.bundles = self.home / "bundles"
        tool["CURRENT"] = root() / "current"

    def require(self, ok, message):
        if not ok:
            raise self.tool["HouseholdError"](message)

    def ask(self, *words):
        """One question to the manager. Its own message comes back when it refuses."""
        done = subprocess.run([str(command()), "--json", *map(str, words)], stdin=subprocess.DEVNULL,
                              capture_output=True, text=True)
        try:
            answer = json.loads(done.stdout)
        except ValueError:
            answer = {}
        problem = answer.get("problem") or {}
        self.require(done.returncode == 0, problem.get("message") or "The manager didn't answer. "
                     "Run `wordperch status`.")
        return answer.get("result") or {}

    def release(self):
        """The build the manager runs, once it is ready."""
        status = self.ask("status")
        self.require(status.get("ready"), "The server isn't ready. Run `wordperch doctor`.")
        return status["release"]

    def verify(self, number):
        release = self.release()
        self.require(release["build"] == number,
                     f"Expected build {number}, but build {release['build']} is running.")
        self.tool["ready"]()
        self.tool["verify_private_reader"]()

    def status(self, check_iphone, expected=None):
        release = self.release()
        self.verify(release["build"] if expected is None else expected)
        print("Serving", release["build"], release["commit"], "through the manager", flush=True)
        if check_iphone:
            self.tool["iphone"](release["build"], commit=release["commit"], status_only=True)
        elif said := self.tool["signing_notice"]():
            print(said, flush=True)

    def next_number(self, installed):
        numbers = [int(path.name) for path in self.tool["BUILDS"].iterdir() if path.name.isdecimal()]
        numbers += [int(found[1]) for path in self.bundles.glob("*.tar")
                    if (found := re.search(r"-(\d+)-linux-", path.name))]
        return max([installed, *numbers]) + 1

    @contextmanager
    def making(self, waiting=None):
        """One build at a time: every build here uses the same source folder and the next free number. [waiting] is
        told before it waits for another one to finish. Without it, a second one is refused."""
        with (self.home / ".making").open("a") as lock:
            try:
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                self.require(waiting, "Another build for this household is running. Run this again when it has finished.")
                waiting("Waiting for the build that is running, such as household prepare")
                fcntl.flock(lock, fcntl.LOCK_EX)
            yield

    def made_for(self, commit):
        """The newest whole bundle made from exactly this commit, by `prepare` or by an update that was interrupted.
        Its own manifest has to say so too."""
        found = []
        for note in self.bundles.glob("*.commit"):
            bundle = note.with_suffix("")
            number = int(re.search(r"-(\d+)-linux-", bundle.name)[1])
            if note.read_text().strip() == commit and self.is_from(bundle, number, commit):
                found.append((number, bundle))
        return max(found, default=None)

    def is_from(self, bundle, number, commit):
        try:
            with tarfile.open(bundle) as archive:
                manifest = json.load(archive.extractfile("manifest.json"))
        except (OSError, KeyError, ValueError, tarfile.TarError):
            return False
        return (manifest.get("build"), manifest.get("commit")) == (number, commit)

    def build(self, number, commit, report, *, ahead=False):
        """One bundle from the clean source of [commit], after the checks a release always had. [ahead] leaves those
        to the update that installs it, because the main gate may still be checking this commit."""
        tool = self.tool
        self.bundles.mkdir(mode=0o700, exist_ok=True)
        tested = tool["gate_passed"](commit)
        report(f"Building bundle {number} at {commit[:12]}" + ("" if ahead else " from origin/main"))
        with tool["release_source"](commit) as src:
            tool["flutter_source"](src)
            for check in [] if ahead else tool["full_checks"](tested):
                tool["run"](*check, cwd=src)
            web = tool["build_flutter_web"](src, number)
            with tempfile.TemporaryDirectory(dir=self.bundles) as made:
                tool["run"]("tools/release/bundle", "--web", web, "--output", made, cwd=src,
                            env=dict(os.environ, WORDPERCH_BUILD_NUMBER=str(number), WORDPERCH_COMMIT=commit))
                bundle = next(Path(made).glob("*.tar"))
                final = self.bundles / bundle.name
                bundle.rename(final)
            plugins = self.bundles / f"plugins-{number}"
            plugins.mkdir(exist_ok=True)
            for path in tool["PLUGINS"]:
                shutil.copyfile(src / path, plugins / Path(path).name)
        if ahead and not tested:
            self.unchecked(final).touch()
        # Last, so that a note always means a whole bundle.
        Path(f"{final}.commit").write_text(commit)
        return final

    @staticmethod
    def unchecked(bundle):
        return Path(f"{bundle}.unchecked")

    def check(self, bundle, commit, report):
        """Runs the checks `prepare` left out, unless the main gate passed this commit since."""
        mark = self.unchecked(bundle)
        if not mark.exists():
            return
        if checks := self.tool["full_checks"](self.tool["gate_passed"](commit)):
            report(f"Checking {commit[:12]}, which the main gate hasn't passed")
            with self.tool["release_source"](commit) as src:
                for check in checks:
                    self.tool["run"](*check, cwd=src)
        mark.unlink()

    def forget_old_bundles(self, installed):
        """Keeps the newest bundles, and always the one that runs now: the TV app is made beside it."""
        notes = sorted(self.bundles.glob("*.commit"), key=lambda path: path.stat().st_mtime, reverse=True)
        for note in notes[KEPT_BUNDLES:]:
            number = int(re.search(r"-(\d+)-linux-", note.name)[1])
            if number == installed:
                continue
            shutil.rmtree(self.bundles / f"plugins-{number}", ignore_errors=True)
            bundle = note.with_suffix("")
            note.unlink()
            for path in (bundle, self.unchecked(bundle)):
                path.unlink(missing_ok=True)

    def prepare(self, commit, server_only, report):
        """Makes what an update to [commit] would install and leaves it for that update. The running server, the
        phone and the TV stay as they are."""
        tool = self.tool
        release = self.release()
        installed = release["build"]
        if release["commit"] == commit or tool["maintenance_only"](release["commit"], commit):
            report(f"Nothing to prepare. Build {installed} already runs what {commit[:12]} would install.")
            return
        if not server_only:
            tool["iphone_config"]()
        with self.making():
            tool["lower_priority"]()
            made = self.made_for(commit)
            ready = made is not None and made[0] > installed
            number = made[0] if ready else self.next_number(installed)
            early = None
            if ready:
                report(f"Bundle {number} is already prepared")
            else:
                if not server_only:
                    report(f"Starting the signed iPhone archive for build {number} on the Mac")
                    early = tool["start_archive"](number, commit)
                try:
                    self.build(number, commit, report, ahead=True)
                finally:
                    if early:
                        early.wait()
            self.forget_old_bundles(installed)
            if not server_only:
                self.prepare_phone(number, commit, report)
        report(f"Prepared build {number} at {commit[:12]}. Nothing was installed.")

    def prepare_phone(self, number, commit, report):
        report(f"Verifying the signed iPhone archive for build {number}")
        try:
            self.tool["iphone"](number, commit=commit)
        except (RuntimeError, subprocess.SubprocessError):
            raise self.tool["HouseholdError"](
                f"The server bundle {number} is prepared, but its iPhone app isn't. Run this again once the Mac "
                "answers, or let the update sign the app.") from None

    @contextmanager
    def ai_settings(self, server, number, report):
        """Puts what ai.json asks for, checked with the server in [server], into the manager's settings. Whatever
        was there comes back if the work inside fails. Gives whether anything changed."""
        kept = self.tool["AGENTS"] / "managed.env"
        before = kept.read_text() if kept.is_file() else None
        with tempfile.TemporaryDirectory(dir=self.home) as folder:
            view = Path(folder) / str(number)
            view.mkdir()
            (view / "server").symlink_to(server)
            text = self.tool["ai_environment"](view, report, unless=before)
        if text is None or text == before:
            yield False
            return
        held = self.with_ai(text)
        try:
            yield True
        except BaseException:
            self.write(root() / "settings.env", held)
            self.restart()
            raise
        kept.parent.mkdir(mode=0o700, exist_ok=True)
        self.write(kept, text)

    def restart(self):
        self.ask("stop")
        self.ask("start")

    def with_ai(self, text):
        """settings.env with the AI lines from [text] in place of the ones there."""
        settings = root() / "settings.env"
        held = settings.read_text() if settings.is_file() else ""
        lines = [line for line in held.splitlines() if not AI_NAMES.match(line.strip())]
        for line in text.splitlines():
            if line.startswith("export "):
                name, value = shlex.split(line)[1].split("=", 1)
                lines.append(f'{name}="{value}"')
        self.write(settings, "\n".join(lines) + "\n")
        return held

    def write(self, path, text):
        with tempfile.NamedTemporaryFile("w", dir=path.parent, prefix=path.name + ".", delete=False) as temp:
            temp.write(text)
        os.chmod(temp.name, 0o600)
        os.replace(temp.name, path)

    def install(self, bundle, number, report):
        with tempfile.TemporaryDirectory(dir=self.bundles) as folder:
            with tarfile.open(bundle) as outer, tarfile.open(fileobj=outer.extractfile("files.tar.zst")) as files:
                files.extractall(folder, filter="data")
            with self.ai_settings(Path(folder), number, report):
                report(f"Giving build {number} to the manager, which tries it on a copy, backs up and switches")
                self.ask("update", "--file", bundle, "--unsigned")

    def install_plugins(self, number):
        folder = self.bundles / f"plugins-{number}"
        waiting = [package for package in sorted(folder.glob("*.wasm"))
                   if not self.tool["placed"](package, root() / "data/plugins")]
        if not waiting:
            return
        manager = root() / "manager/current/wordperch-manager"
        self.ask("stop")
        try:
            for package in waiting:
                done = subprocess.run([str(manager), "plugins", "install", str(package)], capture_output=True,
                                      stdin=subprocess.DEVNULL, text=True, timeout=300)
                if done.returncode:
                    print(f"Plugin {package.name} wasn't installed. Install it on the Plugins page.", flush=True)
        finally:
            self.ask("start")

    def update(self, server_only, progress, *, dry_run=False):
        def report(message):
            print(message, flush=True)
            if progress:
                progress(message)

        tool = self.tool
        commit = tool["main_commit"](report, server_only)
        release = self.release()
        installed = release["build"]
        if release["commit"] != commit and tool["maintenance_only"](release["commit"], commit):
            report("Runtime unchanged. Keeping the active release.")
            commit = release["commit"]
        if dry_run:
            number, bundle = self.choose(release, commit)
            self.preview(number, installed, commit, bundle, server_only, report)
            return number
        with self.making(report):
            number, bundle = self.choose(release, commit)
            if number > installed:
                self.change(number, commit, bundle, server_only, report)
                self.forget_old_bundles(number)
            else:
                with self.ai_settings((root() / "current").resolve(strict=True), number, report) as changed:
                    if changed:
                        self.restart()
        self.verify(number)
        report(f"Web and server ready on build {number}")
        if not server_only:
            report(f"Updating and verifying the paired iPhone on build {number}")
            try:
                tool["iphone"](number, commit=commit, install=True)
            except (RuntimeError, subprocess.SubprocessError):
                print(f"Server {number} is ready. Retry only the phone with tools/release/household push-iphone.",
                      flush=True)
                raise
        return number

    def choose(self, release, commit):
        """The build number for [commit], and its bundle if one was made from exactly that commit."""
        if release["commit"] == commit:
            return release["build"], None
        made = self.made_for(commit)
        if made and made[0] > release["build"]:
            return made
        return self.next_number(release["build"]), None

    def change(self, number, commit, bundle, server_only, report):
        tool = self.tool
        early = None
        if bundle:
            report(f"Using the bundle {number} that was made from {commit[:12]}")
            self.check(bundle, commit, report)
        else:
            if not server_only:
                report(f"Starting the signed iPhone archive for build {number} on the Mac")
                early = tool["start_archive"](number, commit)
            bundle = self.build(number, commit, report)
        if not server_only:
            if early:
                early.wait()
            tool["iphone"](number, commit=commit)
        tool["still_on_main"](commit)
        self.install(bundle, number, report)
        self.install_plugins(number)

    def preview(self, number, installed, commit, bundle, server_only, report):
        self.verify(installed)
        report(f"Dry run. Active server and browser build {installed} verified.")
        if number == installed:
            report(f"Would keep build {installed} at {commit[:12]} without a server restart.")
        else:
            how = "use the prepared bundle" if bundle else "build and test bundle"
            report(f"Would {how} {number} at {commit[:12]}.")
            report("Would let the manager try it on a copy, back up and switch, going back by itself if it isn't ready.")
        if not server_only:
            report(f"Would check the paired iPhone and install build {number} only if required.")
            if said := self.tool["signing_notice"]():
                report(said)
        report("No build or deployment ran. No Mac, iPhone or TV was contacted.")

    def push_iphone(self):
        release = self.release()
        self.verify(release["build"])
        self.tool["iphone"](release["build"], commit=release["commit"], install=True)

    def tv_package(self):
        """The TV app for the build that runs now, made once and kept beside its bundle."""
        release = self.release()
        number, commit = release["build"], release["commit"]
        self.verify(number)
        self.bundles.mkdir(mode=0o700, exist_ok=True)
        apk = self.bundles / f"plugins-{number}" / "wordperch.apk"
        if not apk.is_file():
            apk.parent.mkdir(exist_ok=True)
            with self.making(print), self.tool["release_source"](commit) as src:
                self.tool["run"]("tools/dev/flutter-native", "tv-household", cwd=src,
                                 env=dict(os.environ, WORDPERCH_BUILD_NUMBER=str(number)))
                shutil.copyfile(self.tool["sign_tv_package"](src, number), apk)
        return number, apk


def prepare_takeover(tool, progress):
    """The bundle the switch starts from: main as it is now, with the next build number."""
    keeper = Managed(dict(tool))
    commit = tool["main_commit"](progress, True)
    active = tool["active_build"]()
    with keeper.making(progress):
        made = keeper.made_for(commit)
        if made and made[0] > active:
            keeper.check(made[1], commit, progress)
            return made[1]
        return keeper.build(keeper.next_number(active), commit, progress)


def take_over(tool, *, bundle=None, dry_run=False, go_back=False):
    """Runs the manager's own command. The first time it comes out of the bundle."""
    home = tool["HOME"]
    words = ["takeover", *(["--go-back"] if go_back else ["--from", home, "--file", bundle, "--unsigned"]),
             *(["--dry-run"] if dry_run else [])]
    with tempfile.TemporaryDirectory(dir=home) as folder:
        manager = root() / "manager/current/wordperch-manager"
        if bundle:
            with tarfile.open(bundle) as archive:
                program = archive.extractfile("wordperch").read()
            manager = Path(folder) / "wordperch"
            manager.write_bytes(program)
            manager.chmod(0o700)
        started = time.monotonic()
        try:
            code = subprocess.run([str(manager), *map(str, words)]).returncode
        except FileNotFoundError:
            raise tool["HouseholdError"](
                "The bundle's programs don't start on this computer. On NixOS, set programs.nix-ld.enable = true "
                "and rebuild. Nothing changed.") from None
    if code:
        raise SystemExit(code)
    print(f"Finished in {time.monotonic() - started:.0f} seconds.", flush=True)
