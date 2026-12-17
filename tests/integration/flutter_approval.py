"""Release-mode Flutter sample and separate decision window, offline fixture only."""
from contextlib import contextmanager
import json
from pathlib import Path
import sys
import time
from unittest.mock import patch
from playwright.sync_api import expect, sync_playwright
from flutter_reader import accessible, button, click

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/dev"))
import reader_approval as lab
from reader_approval import review_window


def cancel_by_keyboard(browser):
    request = dict(model="Sample A", passage=lab.PASSAGE, expires=int(time.time())+80,
                   id="b"*43, live=False)
    for key in ("Enter", "Escape"):
        with review_window(browser, request, False, flutter=True) as dialog:
            assert dialog.evaluate("window.wpReview.decision") is None
            dialog.keyboard.press(key)
            dialog.wait_for_function("window.wpReview.decision === false", timeout=2500)


def verify(browser, allow):
    with lab.preview(browser, False, flutter=True) as (page, host, wp, reader, device, bridge):
        errors = []
        page.on("pageerror", lambda e: errors.append(e.name))
        accessible(page)
        try:
            assert not host.live and page.evaluate("typeof window.wpReview === 'undefined'")
            with page.expect_response(bridge + "/account") as account:
                click(page, "Start practice")
            assert account.value.json()["sample"] == "PRACTICE"
            click(page, "Model Sample A")
            click(page, "Sample B")
            with page.expect_response("**/api/v2/intelligence/plan-trial") as sent:
                click(page, "Review request")
            assert sent.value.ok
            body = sent.value.request.post_data_json
            assert body["kind"] == "chatgpt-fixture"
            line = host.receive()
            assert line.startswith("REVIEW ")
            review = json.loads(line[7:])
            assert review["model"] == "Sample B" and review["passage"] == lab.PASSAGE
            assert lab.pending(wp, reader, device, review)
            expect(page.get_by_role("group", name="Practice • No account or charges").get_by_text("Review in WordPerch Personal")).to_be_visible()
            expect(button(page, "Allow once")).to_have_count(0)

            @contextmanager
            def interact(browser, request, live, highlight, *, flutter):
                assert flutter
                assert not live and not highlight and review == request
                with review_window(browser, request, False, flutter=True) as dialog:
                    dialog.on("pageerror", lambda e: errors.append(e.name))
                    assert not dialog.context.cookies()
                    assert dialog.evaluate("!localStorage.length && !sessionStorage.length")
                    accessible(dialog)
                    for w, h in ((402, 874), (874, 402), (1194, 834), (1440, 900), (500, 660)):
                        dialog.set_viewport_size(dict(width=w, height=h))
                        dialog.wait_for_timeout(250)
                        for title in ("Allow once", "Cancel"):
                            expect(button(dialog, title)).to_be_in_viewport(ratio=0.98)
                    assert dialog.evaluate("window.wpReview.decision") is None
                    click(dialog, "Allow once" if allow else "Cancel")
                    assert dialog.evaluate("window.wpReview.decision") is allow
                    click(dialog, "Cancel" if allow else "Allow once")
                    assert dialog.evaluate("window.wpReview.decision") is allow
                    yield dialog

            with patch.object(lab, "review_window", interact):
                lab.prompt(browser, page, host, wp, reader, device, review, flutter=True)
            assert host.receive() == "FINISHED"
            op = wp.request("intelligence/operations/" + body["operation"], session=reader)[0]
            if allow:
                assert op["status"] == "completed" and op["model"] == "Sample B"
                expect(page.get_by_role("group", name="Practice • No account or charges").get_by_text("Mara left the key in Jory’s care by the river.")).to_be_visible()
            else:
                assert op["status"] == "declined" and not op.get("answer")
                expect(page.get_by_role("group", name="Practice • No account or charges").get_by_text("Declined on your computer")).to_be_visible()
            click(page, "End practice")
            expect(page.get_by_role("heading", name="Practice complete")).to_be_visible()
            assert not errors and wp.request("me/intelligence/usage", session=reader)[0] == []
        except Exception:
            print(page.locator("body").aria_snapshot()[:850], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as browsers:
        for engine in (browsers.chromium, browsers.webkit):
            with engine.launch() as browser:
                cancel_by_keyboard(browser)
                for allow in (True, False):
                    verify(browser, allow)
                print(engine.name, "isolated keyboard cancel, sample review, approval and decline passed", flush=True)
