"""Developer-only, Linux x86-64 sign-in and catalog checks. No prompts or provider token handling."""
import hashlib
import json
import os
from pathlib import Path
import platform
import resource
import shutil
import stat
import subprocess
import sys
import tarfile
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lab_state  # noqa: E402  Every lab refuses to run inside an automated test (#163).

ANT_URL = "https://github.com/anthropics/anthropic-cli/releases/download/v2.19.0/ant_2.19.0_linux_amd64.tar.gz"
ANT_PACKAGE = "9bb37a628207f19aac95a8d576bf0c80a4876feb9aa7c7f7b453fb182919594d"
ANT = "b4979e7c72385afc48bf347fdfe8e61e454fcb84c56ac630ba583a297fabeb67"
# The nixpkgs build of Antigravity CLI 1.5.29, as installed (#320). nixpkgs fetched it from Google's bucket under build
# 6487878381993984. Google's release manifest lists another build of 1.5.29, so this is not a checksum Google published.
AGY = "c08ea2c4a5f61fc701ea98d9ab11937ffe50f654f60773c9db9d6d376a69a00b"
APP_VERSION = (Path(__file__).resolve().parents[2] / "VERSION").read_text().strip()
INITIALIZE = {
    "jsonrpc": "2.0", "id": 1, "method": "initialize",
    "params": {"protocolVersion": 1, "clientCapabilities": {},
               "clientInfo": {"name": "WordPerch", "version": APP_VERSION}},
}
FLAGS = ["--disable-telemetry", "--include-default-customizations=false", "--sandbox"]


def check(condition):
    if not condition:
        raise RuntimeError("Harness check failed")


def verify(path, expected):
    with path.open("rb") as stream:
        check(hashlib.file_digest(stream, "sha256").hexdigest() == expected)


def prepare_claude(root):
    # Install no global binary. Verify both the published release asset and its executable.
    package = root / "ant.tar.gz"
    binary = root / "ant"
    subprocess.run(["curl", "--disable", "-fsSL", "--proto", "=https", "--proto-redir", "=https",
                    "--max-time", "45", "--max-filesize", "16000000", "-o", package, ANT_URL],
                   check=True, timeout=50)
    verify(package, ANT_PACKAGE)
    with tarfile.open(package) as archive, binary.open("xb") as destination:
        member = archive.getmember("ant")
        check(member.isfile() and member.size < 80_000_000)
        with archive.extractfile(member) as executable:
            shutil.copyfileobj(executable, destination)
    verify(binary, ANT)
    binary.chmod(0o500)
    return ["--ro-bind", str(binary), "/ant"], "/ant"


def prepare_antigravity():
    binary = Path("/run/current-system/sw/bin/agy").resolve(strict=True)
    check(binary.is_relative_to("/nix/store"))
    verify(binary, AGY)
    closure = subprocess.check_output(["nix-store", "--query", "--requisites", binary.parents[1]],
                                      text=True, timeout=10).splitlines()
    check(0 < len(closure) < 24)
    mounts = []
    for dependency in closure:
        check(Path(dependency).parent == Path("/nix/store"))
        mounts.extend(["--ro-bind", dependency, dependency])
    return mounts, str(binary)


def sandbox(profile, mounts, binary, online=False):
    # An empty home in private volatile storage. No parent environment, user files,
    # login profiles, credential agents, local D-Bus, project, MCP servers or shell.
    args = ["bwrap", "--unshare-all", "--new-session", "--die-with-parent", "--clearenv",
            "--tmpfs", "/tmp", "--dev", "/dev", "--proc", "/proc",
            "--bind", str(profile), "/lab", "--chdir", "/lab", "--setenv", "HOME", "/lab",
            "--setenv", "ANTHROPIC_CONFIG_DIR", "/lab/console", "--setenv", "PATH", "/empty"]
    if online:
        args.extend(["--share-net", "--ro-bind", "/etc/resolv.conf", "/etc/resolv.conf",
                     "--ro-bind", "/etc/hosts", "/etc/hosts",
                     "--ro-bind", "/etc/ssl/certs/ca-certificates.crt", "/etc/ssl/certs/ca-certificates.crt"])
    return [*args, *mounts, binary]


def preflight(name, command):
    if name == "claude-console":
        for action in [["auth", "login"], ["models", "list"], ["auth", "logout"]]:
            help_text = subprocess.check_output([*command, *action, "--help"], timeout=8, text=True)
            check("ant " + " ".join(action) in help_text)
        print("Verified Anthropic CLI 2.19.0 with login, catalog and logout commands.")
    else:
        raw = subprocess.check_output([*command, "acp", *FLAGS],
                                      input=json.dumps(INITIALIZE).encode() + b"\n", timeout=10)
        check(len(raw) < 65536)
        reply = json.loads(raw)
        check(reply["id"] == 1 and reply["jsonrpc"] == "2.0")
        result = reply["result"]
        check(result["protocolVersion"] == 1 and result["agentInfo"]["version"] == "1.5.29")
        check("oauth-personal" in {item["id"] for item in result["authMethods"]})
        print("Verified Antigravity 1.5.29, ACP v1 and personal Google sign-in support.")


def sign_in(name, command, report):
    print("Open the official CLI link in your own browser. Keep it private.", flush=True)
    report("login")
    if name == "claude-console":
        try:
            subprocess.run([*command, "auth", "login", "--profile", "wordperch-lab",
                            "--no-browser", "--timeout", "3m"], check=True, timeout=195)
            report("catalog")
            raw = subprocess.check_output([*command, "models", "list", "--profile", "wordperch-lab",
                                           "--format", "jsonl", "--max-items", "100"], timeout=30)
            check(0 < len(raw) <= 2_000_000)
            models = [json.loads(row)["id"] for row in raw.splitlines()]
            check(models and all(isinstance(model, str) and model for model in models))
            print("Claude Console returned", len(models), "model entries.")
            report("models", len(models))
        finally:
            # Only this disposable profile is visible, even when the host has a CLI sign-in.
            try:
                result = subprocess.run([*command, "auth", "logout", "--profile", "wordperch-lab"],
                                        timeout=20, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                check(result.returncode == 0)
                print("Claude Console logout returned successfully.")
                report("logged-out")
            except (RuntimeError, subprocess.SubprocessError):
                report("check-logout")
                print("Logout unconfirmed. Check authorized applications in Claude Console.")
    else:
        try:
            subprocess.run([*command, "acp", "--login", *FLAGS], check=True, timeout=195)
            report("catalog")
            subprocess.run([*command, "models"], check=True, timeout=30)
            report("catalog-returned")
            print("The Antigravity catalog command completed. Check its output above.")
        finally:
            print("Local trial state will be removed. Review Google Account connections for remote access.")


def confirm():
    print("\nTo sign in, type CONNECT and press Enter. Type SKIP to continue without signing in.")
    while True:
        decision = input("I am eligible and agree to this check  [CONNECT / SKIP]  ").strip().upper()
        if decision in ("CONNECT", "SKIP"):
            return decision == "CONNECT"
        print("No action taken. Type CONNECT or SKIP, then press Enter.", flush=True)


def run_check(name, dry=False, report=lambda *_: None):
    check(name in ("claude-console", "antigravity"))
    check(dry or (sys.stdin.isatty() and sys.stdout.isatty()))
    check(platform.system() == "Linux" and platform.machine() == "x86_64")
    runtime = Path(os.environ["XDG_RUNTIME_DIR"])
    attrs = runtime.lstat()
    check(runtime.is_absolute() and stat.S_ISDIR(attrs.st_mode) and attrs.st_uid == os.getuid())
    check(stat.S_IMODE(attrs.st_mode) == 0o700)
    check(subprocess.check_output(["stat", "-fc", "%T", runtime], text=True).strip() == "tmpfs")
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    os.umask(0o077)
    with tempfile.TemporaryDirectory(prefix="wordperch-lab-", dir=runtime) as directory:
        root = Path(directory)
        mounts, binary = prepare_claude(root) if name == "claude-console" else prepare_antigravity()
        precheck = root / "offline"
        precheck.mkdir()
        preflight(name, sandbox(precheck, mounts, binary))
        if dry:
            return
        print("Only use your own eligible adult account and workspace on a private computer.")
        print("The official CLI handles login and lists models. No inference, book data or WordPerch server.")
        print("A private temporary profile is removed on normal exit. Check provider access after interruption.")
        if name == "claude-console":
            print("Claude Console developer workspace only. Separate API billing. This check never uses your Claude chat allowance.")
            print("https://privacy.claude.com/   https://www.anthropic.com/legal/commercial-terms")
        else:
            print("Personal Google account. The vendor CLI can send service and diagnostic data.")
            print("https://antigravity.google/terms/   https://policies.google.com/privacy")
        report("ready")
        if not confirm():
            report("skipped")
            print("Cancelled before sign-in.")
            return
        profile = root / "profile"
        profile.mkdir()
        sign_in(name, sandbox(profile, mounts, binary, online=True), report)
    report("cleaned")


if __name__ == "__main__":
    lab_state.start()
    try:
        check(len(sys.argv) == 2 or sys.argv[2:] == ["--check"])
        run_check(sys.argv[1], dry=sys.argv[2:] == ["--check"])
    except (OSError, RuntimeError, ValueError, KeyError, TypeError, EOFError, KeyboardInterrupt,
            subprocess.SubprocessError, tarfile.TarError):
        sys.exit("Check incomplete. Verify the pinned CLI, secure runtime and account access before retrying.")
