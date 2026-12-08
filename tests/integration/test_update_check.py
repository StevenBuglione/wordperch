import json
from pathlib import Path
import runpy
import subprocess
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
COMMAND = ROOT / "ops/check-v2-update"
MODULE = runpy.run_path(str(COMMAND))


def release(tag, architecture="amd64", **changes):
    filename = f"wordperch-v2-linux-{architecture}.tar.gz"
    assets = [{
        "name": name, "digest": "sha256:" + "1" * 64, "state": "uploaded",
        "browser_download_url": f"https://github.com/StevenBuglione/wordperch/releases/download/{tag}/{name}",
    } for name in (filename, filename + ".sigstore.json")]
    return {"tag_name": tag, "draft": False, "prerelease": False, "assets": assets, **changes}


class UpdateCheckTest(unittest.TestCase):
    def test_pinned_mode_does_not_read_even_an_explicit_source(self):
        result = subprocess.check_output([sys.executable, str(COMMAND), "2.0.0", "--from-json", "/missing"], text=True)
        self.assertEqual({"state": "pinned"}, json.loads(result))

    def test_only_complete_newer_same_major_stable_releases_are_reported(self):
        releases = [release("v2.0.9"), release("v2.0.10"), release("v3.0.0"), release("v2.1.1", draft=True),
                    release("v2.1.2", prerelease=True), release("v2.1.3", "arm64"), release("v2.1.4", assets=[])]
        bad = release("v2.1.5")
        bad["assets"][0]["browser_download_url"] = "https://elsewhere.test/file"
        latest = MODULE["select"]((2, 0, 0), "amd64", releases + [bad])
        self.assertEqual("v2.0.10", latest["version"])
        self.assertEqual(2, len(latest["assets"]))
        self.assertEqual({"state": "up_to_date"}, MODULE["select"]((2, 1, 5), "amd64", releases + [bad]))
        self.assertEqual("v2.1.3", MODULE["select"]((2, 0, 0), "arm64", releases)["version"])
