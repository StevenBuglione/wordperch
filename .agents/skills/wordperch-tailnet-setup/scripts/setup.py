"""Create a private gateway config or build a personalized Even Hub package."""

import argparse
import getpass
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
from urllib.parse import urlsplit
import warnings


SHARED_GATEWAY = "https://library.wordperch.internal/wordperch"


def serve_gateway(gateway):
    label = r"[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?"
    match = re.fullmatch(
        rf"(?i:https://({label}\.{label}\.ts\.net))(?::([1-9][0-9]{{0,4}}))?(/wordperch|/flowread)/?",
        gateway.strip(),
    )
    if not match or (match[2] and int(match[2]) > 65535):
        raise argparse.ArgumentTypeError("Use the HTTPS address printed by Tailscale Serve, ending in /wordperch.")
    port = f":{match[2]}" if match[2] not in (None, "443") else ""
    return f"https://{match[1].lower()}{port}{match[3]}"


def package_id(value):
    if not re.fullmatch(r"[a-z][a-z0-9]*(?:\.[a-z][a-z0-9]*)+", value):
        raise argparse.ArgumentTypeError("Use your Even Hub package ID, such as com.yourhandle.wordperch.")
    if value == "com.wordperch.reader":
        raise argparse.ArgumentTypeError("Choose a package ID for your own Even Hub project.")
    return value


def write_config(args):
    data_dir = args.data_dir.expanduser().resolve()
    config = data_dir / "config.json"
    if config.exists() or config.is_symlink():
        raise SystemExit(f"Existing configuration at {config}. Reuse it or edit it in place.")
    web_root = args.web_root.expanduser().resolve() if args.web_root else None
    if web_root and not (web_root / "index.html").is_file():
        raise SystemExit("Build Wordperch before pointing --web-root at its dist directory.")

    login = input("Tailscale login on the reader's iPhone: ").strip()
    if not login or any(character.isspace() for character in login):
        raise SystemExit("Enter the exact Tailscale account login.")
    # Abort if a terminal cannot hide the feed URL or password.
    with warnings.catch_warnings():
        warnings.simplefilter("error", getpass.GetPassWarning)
        feed = getpass.getpass("Kavita or calibre OPDS feed URL (hidden): ").strip()
        try:
            parsed = urlsplit(feed)
            port = parsed.port  # Raises ValueError for invalid ports.
            valid = (parsed.scheme in ("http", "https") and parsed.hostname and port != 0
                     and parsed.username is None and not parsed.fragment)
        except ValueError:
            valid = False
        if not valid or any(character.isspace() for character in feed):
            raise SystemExit("Enter a valid OPDS feed URL. Enter any HTTP login in the separate prompts.")
        user = input("Upstream HTTP username (leave blank if unused): ").strip()
        password = getpass.getpass("Upstream HTTP password (hidden): ") if user else ""

    gateway_origin = args.gateway.rsplit("/", 1)[0]
    settings = {
        "FLOWREAD_OPDS": feed,
        "FLOWREAD_OPDS_USER": user,
        "FLOWREAD_OPDS_PASSWORD": password,
        "FLOWREAD_TAILSCALE_LOGIN": login,
        "FLOWREAD_GATEWAY_TOKEN": "",
        "FLOWREAD_ALLOWED_ORIGINS": f"{gateway_origin} capacitor://localhost http://127.0.0.1:25425",
        "FLOWREAD_DB": str(data_dir / "library.sqlite3"),
        "FLOWREAD_PORT": str(args.port),
    }
    if args.vault:
        settings["WORDPERCH_VAULT"] = str(args.vault.expanduser().resolve())
    if args.ai_url:
        settings.update(WORDPERCH_AI_URL=args.ai_url, WORDPERCH_AI_ADAPTER=args.ai_adapter,
                        WORDPERCH_AI_MODEL=args.ai_model or "")
    if web_root:
        settings["FLOWREAD_WEB_ROOT"] = str(web_root)
    data_dir.mkdir(mode=0o700, parents=True, exist_ok=True)
    fd = os.open(config, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    with os.fdopen(fd, "w", encoding="utf-8") as handle:
        json.dump(settings, handle, indent=2)
        handle.write("\n")
    print(f"Gateway configuration saved to {config}")


def pack(args):
    repo = args.repo.expanduser().resolve()
    source_manifest = repo / "app.json"
    if not source_manifest.is_file() or not (repo / "server" / "flowread.py").is_file():
        raise SystemExit("Run from the Wordperch repo or pass --repo /path/to/wordperch.")

    npm = shutil.which("npm")
    node = shutil.which("node")
    cli = repo / "node_modules" / "@evenrealities" / "evenhub-cli"
    if not npm or not node or not (cli / "package.json").is_file():
        raise SystemExit("Install Node and run npm ci in the Wordperch repo first.")

    manifest = json.loads(source_manifest.read_text(encoding="utf-8"))
    if args.package_id:
        manifest["package_id"] = args.package_id
    manifest["permissions"] = [entry for entry in manifest.get("permissions", []) if entry["name"] != "network"]
    manifest["permissions"].append({
        "name": "network",
        "desc": "Browse your private library and sync reading progress.",
        "whitelist": [args.gateway.rsplit("/", 1)[0]],
    })
    cli_entry = json.loads((cli / "package.json").read_text(encoding="utf-8"))["bin"]["evenhub"]
    suffix = "-shared" if args.gateway == SHARED_GATEWAY else ""
    output = repo / "build" / f"{manifest['package_id']}-{manifest['version']}{suffix}.ehpk"
    output.parent.mkdir(exist_ok=True)
    shared_gateway = args.gateway if args.gateway == SHARED_GATEWAY else ""
    subprocess.run([npm, "run", "build"], cwd=repo, check=True,
                   env={**os.environ, "VITE_WORDPERCH_SHARED_GATEWAY": shared_gateway})
    with tempfile.TemporaryDirectory(dir=output.parent) as directory:
        staged_manifest = Path(directory) / "app.json"
        staged_package = Path(directory) / "Wordperch.ehpk"
        staged_manifest.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
        subprocess.run([
            node, str(cli / cli_entry), "pack", str(staged_manifest), str(repo / "dist"),
            "-o", str(staged_package), "--sdk-ver", manifest["min_sdk_version"],
        ], cwd=repo, check=True)
        staged_package.replace(output)
    print(f"Even package: {output}")
    if shared_gateway:
        print(f"The shared build connects to {shared_gateway} automatically.")
    else:
        print(f"In Wordperch Settings, enter {args.gateway}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    subcommands = parser.add_subparsers(dest="command", required=True)
    config = subcommands.add_parser("config", help="Write a private OPDS gateway configuration.")
    config.add_argument("--data-dir", type=Path, default=Path.home() / ".config" / "wordperch")
    config.add_argument("--port", type=int, default=8785, metavar="PORT", help="Loopback port (default 8785).")
    config.add_argument("--web-root", type=Path, help="Built dist directory for the optional iPhone web reader.")
    config.add_argument("--vault", type=Path, help="Existing writable Obsidian vault. Defaults to Wordperch Vault beside the database.")
    config.add_argument("--ai-url", help="Full inference or private harness endpoint for quizzes and note discussions.")
    config.add_argument("--ai-adapter", choices=["http", "ollama", "openai"], default="http")
    config.add_argument("--ai-model", help="Model for the Ollama or chat-completions adapter.")
    build = subcommands.add_parser("pack", help="Build an Even app for the shared private name or a Serve origin.")
    for subcommand in (config, build):
        origin = subcommand.add_mutually_exclusive_group(required=True)
        origin.add_argument("--gateway", type=serve_gateway, help="Tailnet-specific Tailscale Serve URL.")
        origin.add_argument("--shared", dest="gateway", action="store_const", const=SHARED_GATEWAY,
                            help="Use the common Wordperch split-DNS name.")
    build.add_argument("--package-id", type=package_id, help="Required for a tailnet-specific Even Hub build.")
    build.add_argument("--repo", type=Path, default=Path.cwd())
    args = parser.parse_args()
    try:
        if args.command == "config":
            if not 1 <= args.port <= 65535:
                config.error("--port must be between 1 and 65535")
            write_config(args)
        else:
            if args.gateway != SHARED_GATEWAY and not args.package_id:
                build.error("--package-id is required when using --gateway")
            pack(args)
    except getpass.GetPassWarning:
        parser.exit(1, "Use an interactive terminal so OPDS credentials can be entered privately.\n")
    except (EOFError, KeyboardInterrupt):
        parser.exit(1, "\nSetup cancelled.\n")
    except (OSError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
