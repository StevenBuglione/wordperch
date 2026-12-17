"""Build the last shipping Kotlin UI in a disposable directory, even after retirement."""
from contextlib import contextmanager
import os
from pathlib import Path
import subprocess
from tarfile import open as open_tar
from tempfile import TemporaryDirectory, TemporaryFile

ROOT = Path(__file__).resolve().parents[2]
SHIPPING = "db864662113a2885e69f3836181da25b6b8e7a00"
DEBUG = Path("apps/android/build/outputs/apk/debug/android-debug.apk")
RELEASE = Path("apps/android/build/outputs/apk/release/android-release-unsigned.apk")
HOUSEHOLD = Path("apps/android/build/outputs/apk/household/android-household.apk")


def shipping(directory):
    """Never build a baseline from mutable checkout files or stale build output."""
    source = directory / "shipping"
    source.mkdir()
    with TemporaryFile() as stream:
        subprocess.run(["git", "archive", "--format=tar", SHIPPING], check=True, cwd=ROOT, stdout=stream)
        stream.seek(0)
        with open_tar(fileobj=stream) as archive:
            archive.extractall(source, filter="data")
    if (ROOT / ".android-sdk").is_dir():
        (source / ".android-sdk").symlink_to((ROOT / ".android-sdk").resolve(), target_is_directory=True)
    return source


def gradle(source, *tasks, version=200):
    # The historical household variant used debug signing. Isolate its key
    # and prevent replaying signed APKs from the operator's build cache.
    home = source.parent / "shipping-android-home"
    home.mkdir(exist_ok=True)
    wrapper = "tools/dev/gradlew" if Path("/etc/NIXOS").exists() else "./gradlew"
    subprocess.run([wrapper, "--no-daemon", "--console=plain", "--no-build-cache",
                    f"-PwordperchBuild={version}", *tasks], cwd=source, check=True,
                   env=dict(os.environ, ANDROID_USER_HOME=str(home)))


@contextmanager
def shipping_web():
    with TemporaryDirectory() as tmp:
        source = shipping(Path(tmp))
        gradle(source, ":apps:web-kmp:verifyWebDistribution")
        yield source / "apps/web-kmp/build/dist/wasmJs/productionExecutable"
