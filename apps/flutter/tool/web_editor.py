"""Adapt the pinned AppFlowy browser platform probe in the disposable web build."""
import json
from pathlib import Path
import shutil
from urllib.parse import urlparse, unquote


def prepare(stage):
    config = stage / ".dart_tool/package_config.json"
    packages = json.loads(config.read_text())
    editor, = (p for p in packages["packages"] if p["name"] == "appflowy_editor")
    uri = urlparse(editor["rootUri"])
    if uri.scheme != "file":
        raise ValueError("Expected the locked AppFlowy checkout")
    source = Path(unquote(uri.path))
    target = stage / ".dart_tool/web_appflowy_editor"
    target_uri = target.resolve().as_uri() + "/"
    if editor["rootUri"] == target_uri and (target / "lib/src/editor/util/platform_extension.dart").is_file():
        return
    if target.exists():
        shutil.rmtree(target)
    # Keep Pub's shared git checkout and the phone/TV builds untouched.
    shutil.copytree(source / "lib", target / "lib")
    shutil.copy2(source / "pubspec.yaml", target)
    for name in ("assets", "LICENSE"):
        entry = source / name
        if entry.is_dir():
            shutil.copytree(entry, target / name)
        elif entry.is_file():
            shutil.copy2(entry, target)
    probe = target / "lib/src/editor/util/platform_extension.dart"
    text = probe.read_text()
    for old, new in [
        ("package:universal_html/html.dart", "package:web/web.dart"),
        ("window.navigator.platform?.toLowerCase() ?? ''", "window.navigator.platform.toLowerCase()"),
    ]:
        if text.count(old) != 1:
            raise ValueError("Review the AppFlowy platform probe before upgrading")
        text = text.replace(old, new)
    probe.write_text(text)
    editor["rootUri"] = target.resolve().as_uri() + "/"
    config.write_text(json.dumps(packages))


if __name__ == "__main__":
    prepare(Path.cwd())
