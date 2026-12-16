"""Exercise the existing free companion sample through two isolated Flutter readers."""
from contextlib import contextmanager
import json
from pathlib import Path
import sys
from unittest.mock import patch

from playwright.sync_api import expect, sync_playwright
from flutter_reader import accessible, button, click

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/dev"))
import reader_approval as lab
from reader_approval import review_window


def verify(browser, cancel):
    with lab.preview(browser, False, companion=True, flutter=True) as fixture:
        desktop, host, wp, reader, device, bridge = fixture
        errors = []
        desktop.on("pageerror", lambda e: errors.append(e.name))
        accessible(desktop)
        expect(button(desktop, "Start practice")).to_be_visible()
        with desktop.expect_response(bridge + "/account") as connected:
            click(desktop, "Start practice")
        assert lab.starts_companion(connected.value, bridge)
        expect(button(desktop, "Model Sample A")).to_be_visible()
        phone, session = lab.companion_reader(browser, host, wp, reader, device)
        phone.on("pageerror", lambda e: errors.append(e.name))
        try:
            accessible(phone)
            with phone.expect_response("**/api/v2/intelligence/companion") as started:
                click(phone, "Request sample")
            assert started.value.ok
            handoff = started.value.json()
            op = handoff["operation"]
            assert started.value.request.post_data_json == {"operation": op}
            assert handoff["target"] == "Reader" and len(handoff["code"]) == 6
            path = "intelligence/companion/" + op
            wp.request(path, session=reader, status=409)
            assert not wp.request("me/intelligence/devices", session=session)[0]
            desktop.bring_to_front()
            with desktop.expect_response("**/api/v2/intelligence/companion/review") as accepted:
                click(desktop, "Review Reader request")
            assert accepted.value.status == 204 and accepted.value.request.post_data_json["operation"] == op
            line = host.receive()
            assert line.startswith("REVIEW ")
            request = json.loads(line[7:])
            assert request["requester"] == "Reader " + handoff["code"] and request["passage"] == lab.PASSAGE
            assert request["model"] == "Sample A" and not request["live"]
            assert lab.pending(wp, reader, device, request)
            assert not lab.pending(wp, reader, device, dict(request, requester="TV " + handoff["code"]))

            @contextmanager
            def interact(browser, review, live, highlight, *, flutter):
                assert flutter and not live and not highlight and request == review
                with review_window(browser, review, live, flutter=True) as dialog:
                    accessible(dialog)
                    if cancel:
                        phone.bring_to_front()
                        with phone.expect_response("**/api/v2/" + path + "/cancel") as cancelled:
                            click(phone, "Cancel request")
                        assert cancelled.value.ok and not lab.pending(wp, reader, device, request)
                        dialog.bring_to_front()
                    # Even an affirmative click after withdrawal must not release the answer.
                    click(dialog, "Allow once")
                    assert dialog.evaluate("wpReview.decision") is True
                    yield dialog

            with patch.object(lab, "review_window", interact):
                lab.prompt(browser, desktop, host, wp, reader, device, request, flutter=True)
            assert host.receive() in ("STOPPED", "FINISHED")
            if not cancel:
                phone.bring_to_front()
                expect(button(phone, "Done")).to_be_visible(timeout=9000)
                answer = "Mara left Jory with the iron key by the river."
                assert answer in phone.locator("body").aria_snapshot()
                assert answer not in desktop.locator("body").aria_snapshot()
            result = wp.request(path, session=session)[0]
            if cancel:
                assert result["status"] in ("declined", "cancelled") and not result.get("answer")
            else:
                assert result["status"] == "completed"
                assert result["answer"] == "Mara left Jory with the iron key by the river."
            owner = wp.request("me/intelligence/devices", session=reader)[0][0]
            assert not owner["trial"].get("answer") and not (owner.get("handoff") or {}).get("answer")
            assert not wp.request("me/intelligence/usage", session=reader)[0] and not errors
            print(browser.browser_type.name, "companion", "withdrawn" if cancel else "approved", flush=True)
        finally:
            phone.context.close()


if __name__ == "__main__":
    with sync_playwright() as browsers:
        for engine in (browsers.chromium, browsers.webkit):
            with engine.launch() as browser:
                for cancel in (False, True):
                    verify(browser, cancel)
