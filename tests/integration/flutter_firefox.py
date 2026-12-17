"""Check Firefox navigation and offline reading, plus optional Kotlin rollback on Linux."""
import argparse
import os
import subprocess

from playwright.sync_api import sync_playwright

from flutter_history import verify as history
from flutter_saved import verify as saved
from flutter_shell_update import verify as upgrade
from flutter_shipping import shipping_web


def rollback(firefox):
    # The frozen Compose host requires WebGL 2, unavailable on the headless
    # Firefox backend. Use a throwaway X display, never the user's desktop.
    with shipping_web() as previous, subprocess.Popen(
        ["Xvfb", "-displayfd", "1", "-screen", "0", "1920x1080x24", "-nolisten", "tcp"],
        stdout=subprocess.PIPE, text=True,
    ) as server:
        try:
            number = server.stdout.readline().strip()
            if not number.isdecimal():
                raise RuntimeError("Could not start the isolated display for the Compose baseline")
            env = dict(os.environ, DISPLAY=":" + number, MOZ_ENABLE_WAYLAND="0",
                       GDK_BACKEND="x11", LIBGL_ALWAYS_SOFTWARE="1")
            with firefox.launch(headless=False, env=env, firefox_user_prefs={"webgl.force-enabled": True}) as browser:
                probe = browser.new_page()
                if not probe.evaluate("!!document.createElement('canvas').getContext('webgl2')"):
                    raise RuntimeError("The Kotlin baseline requires WebGL 2 on the isolated X display")
                probe.close()
                upgrade(browser, previous)
        finally:
            server.terminate()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rollback", action="store_true", help="Include both clients on Xvfb with software OpenGL")
    args = parser.parse_args()
    with sync_playwright() as pw:
        with pw.firefox.launch() as browser:
            print("Firefox", browser.version, flush=True)
            history(browser, 402, 874)
            history(browser, 1194, 834)
            saved(browser)
            saved(browser, comic=True)
        if args.rollback:
            rollback(pw.firefox)
