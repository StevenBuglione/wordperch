"""Offline KMP reader → signed sample → isolated KMP confirmation → private result.

All runs use the synthetic account. There is intentionally no live option in this test.
"""
import argparse
from base64 import b64encode
import json
import os
from pathlib import Path
import shutil
import sys
from uuid import uuid4
from contextlib import contextmanager
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/dev"))
import reader_approval
from reader_approval import pending, review_window, preview, PASSAGE
from playwright.sync_api import TimeoutError as PlaywrightTimeout, sync_playwright


def capture(page, folder, name):
    page.wait_for_timeout(650)
    if folder:
        page.screenshot(path=str(folder/(name + ".png")))


def check_usage_link(browser, notes=False):
    """Isolated link fixture. No account, real navigation or system browser is involved."""
    context = browser.new_context(service_workers="block")
    try:
        page = context.new_page()
        settings = "http://127.0.0.1:9000/reader/#/settings/intelligence"
        context.route("**/*", lambda r: r.fulfill(content_type="text/html", body="<button>Usage</button>")
                      if r.request.url == settings.split("#")[0] else r.abort())
        notebook = settings.replace("settings/intelligence", "notebook")
        reader_approval.enable_usage_link(page, settings, notebook=notebook if notes else None)
        with patch.object(reader_approval.subprocess, "Popen") as opened:
            page.goto(settings)
            page.evaluate("""url => {
                document.querySelector('button').onclick = () => window.open(url, '_blank', 'noopener,noreferrer')
            }""", reader_approval.USAGE)
            page.get_by_role("button").click()
            page.wait_for_timeout(250)
            assert opened.call_count == 1 and opened.call_args.args[0] == ["xdg-open", reader_approval.USAGE]
            page.goto(settings.replace("intelligence", "privacy"))
            page.get_by_role("button").click()
            page.wait_for_timeout(250)
            assert opened.call_count == 1
            page.goto(notebook)
            page.get_by_role("button").click()
            page.wait_for_timeout(250)
            assert opened.call_count == (2 if notes else 1)
    finally:
        context.close()
    print("Usage link passed • fixed destination and permitted pages", flush=True)


def exercise(browser, mode, folder):
    with preview(browser, False) as (page, host, wp, reader, device, bridge):
        assert not host.live
        assert page.evaluate("typeof window.wordperchUsage === 'undefined'")
        errors = []
        page.on("pageerror", lambda err: errors.append(err.name))
        page.wait_for_timeout(1600)
        capture(page, folder, "start")
        with page.expect_response(bridge + "/account") as connected:
            page.mouse.click(645, 252)
        assert connected.value.json()["sample"] == "PRACTICE"
        page.wait_for_timeout(500)
        capture(page, folder, "catalog")
        page.mouse.click(606, 185)
        capture(page, folder, "models")
        page.mouse.click(620, 432)
        capture(page, folder, "selected")
        with page.expect_response("**/api/v2/intelligence/plan-trial") as sent:
            page.mouse.click(582, 347)
        assert sent.value.ok
        body = sent.value.request.post_data_json
        assert body["kind"] == "chatgpt-fixture"
        capture(page, folder, "pending")
        line = host.receive()
        assert line.startswith("REVIEW ")
        review = json.loads(line[7:])
        assert review["model"] == "Sample B" and not review["live"] and review["passage"] == PASSAGE
        assert pending(wp, reader, device, review)
        assert page.evaluate("typeof window.wpReview === 'undefined'")
        host.send("ALLOW " + "B"*43)
        assert pending(wp, reader, device, review)
        @contextmanager
        def interact(browser, request, live, highlight=False, *, flutter=False):
            assert not flutter
            assert not highlight and not live and request == review
            with review_window(browser, request, live) as prompt:
                assert not prompt.context.cookies() and prompt.evaluate("!localStorage.length && !sessionStorage.length")
                prompt.on("pageerror", lambda err: errors.append(err.name))
                if mode == "allow":
                    for label,w,h in (("phone",402,874), ("landscape",874,402), ("tablet",1194,834),
                                      ("desktop",1440,900), ("compact",500,660)):
                        prompt.set_viewport_size({"width":w,"height":h})
                        capture(prompt,folder,"review-"+label)
                    prompt.mouse.click(340,534)
                elif mode == "decline":
                    prompt.keyboard.press("Enter")
                elif mode == "escape":
                    prompt.keyboard.press("Escape")
                elif mode == "cancel":
                    with page.expect_response("**/api/v2/intelligence/operations/*/cancel") as stopped:
                        page.mouse.click(605,320)
                    assert stopped.value.ok and not pending(wp, reader, device, review)
                elif mode == "revoke":
                    with page.expect_response(bridge + "/account") as revoked:
                        page.mouse.click(605,393)
                    assert revoked.value.json()["ended"]
                prompt.wait_for_timeout(330)
                if mode == "close":
                    prompt.close()
                elif mode not in ("cancel", "revoke"):
                    answer = prompt.evaluate("window.wpReview.decision")
                    assert answer is (mode == "allow"), (mode, answer)
                    prompt.mouse.click(340,534)
                    assert prompt.evaluate("window.wpReview.decision") is answer
                yield prompt

        with patch.object(reader_approval, "review_window", interact):
            reader_approval.prompt(browser, page, host, wp, reader, device, review)
        # Even a second approval racing cancellation or sign-out must have no effect.
        host.send("ALLOW " + review["id"])
        if mode != "revoke":
            stage = host.receive()
            assert stage == ("STOPPED" if mode == "cancel" else "FINISHED"), stage
        page.wait_for_timeout(2200)
        capture(page, folder, mode)
        op = wp.request("intelligence/operations/" + body["operation"],session=reader)[0]
        if mode == "allow":
            assert op["status"] == "completed" and op["model"] == "Sample B"
            assert op["answer"] == "Mara left the key in Jory’s care by the river."
            assert wp.request("intelligence/plan-trial", session=reader, body=body)[0] == op
        else:
            assert op["status"] in ("cancelled","declined") and not op.get("answer"), op["status"]
        assert not errors and wp.request("me/intelligence/usage",session=reader)[0] == []
        print("Kotlin desktop sample passed •",mode,flush=True)


def reopen_saved_explanation(browser, wp, kept, folder):
    """A new reader session can review the saved copy without the personal connector."""
    _, session = wp.request("auth/kavita", body={"key": "synthetic-reader"})
    name, value = session.split("=", 1)
    context = browser.new_context(service_workers="block", viewport={"width":1194, "height":834},
                                  screen={"width":402, "height":874}, has_touch=True)
    try:
        context.route("**/*", lambda r: r.continue_() if r.request.url.startswith(wp.origin + "/") else r.abort())
        context.add_cookies([dict(name=name, value=value, url=wp.origin, httpOnly=True)])
        page = context.new_page()
        page.set_default_timeout(8500)
        page.add_init_script('localStorage.setItem("wordperch.welcomed","1")')
        writes, errors = [], []
        page.on("pageerror", lambda err: errors.append(err.name))
        page.on("request", lambda r: writes.append(r) if r.method == "POST" else None)
        page.goto(wp.origin + "/reader/#/")
        saved = page.get_by_role("button", name="Saved explanation", exact=True)
        saved.wait_for()
        capture(page, folder, "saved-home")
        with page.expect_response("**/api/v2/notebook") as opened:
            saved.tap(force=True)
        assert kept in opened.value.json()["notes"]
        title = kept["body"].removesuffix("\n\n#explanation")
        page.get_by_role("heading", name=title, exact=True).wait_for()
        page.get_by_text(kept["quote"], exact=True).first.wait_for()
        capture(page, folder, "saved-tablet")
        # Follow the exact passage link both ways, without entering Explain again.
        # The sample source is a card. Its preview must not give away the answer.
        question = "Who has the iron key?"
        source = page.get_by_role("button", name="Flashcard " + question, exact=True)
        assert "Mara left it with Jory." not in source.inner_text()
        source.tap(force=True)
        page.get_by_role("heading", name=question, exact=True).wait_for()
        capture(page, folder, "saved-source")
        page.get_by_role("button", name="Saved explanation " + title, exact=True).tap(force=True)
        page.get_by_role("heading", name=title, exact=True).wait_for()
        assert not any("/intelligence/" in r.url or r.url.endswith("/ask") for r in writes)
        # Exercise the production Compose insets bridge, including the home indicator.
        devtools = context.new_cdp_session(page)
        devtools.send("Emulation.setSafeAreaInsetsOverride", {"insets": {"top": 54, "bottom": 34}})
        page.set_viewport_size(dict(width=402, height=874))
        capture(page, folder, "saved-phone")
        page.get_by_role("button", name="Read passage", exact=True).tap(force=True)
        page.wait_for_url(wp.origin + "/reader/#/reader/" + kept["bookId"])
        page.get_by_text(kept["quote"], exact=False).first.wait_for()
        capture(page, folder, "saved-passage")
        # Long-press the first word of the cited line in the synthetic book.
        line = page.get_by_text(kept["quote"], exact=False).first.bounding_box()
        assert line and line["width"] > 40 and line["height"] > 12, line
        with page.expect_request("**/api/v2/books/*/word") as lookup:
            page.mouse.move(line["x"] + 12, line["y"] + 11)
            page.mouse.down()
            page.wait_for_timeout(840)
            page.mouse.up()
        payload = lookup.value.post_data_json
        location = payload["location"]
        assert payload["word"] == "Mara" and payload["operationId"] and "sentence" not in payload
        assert location["edition"] and location["href"] == kept["href"].split("#")[0]
        assert location["start"] == 0 and location["end"] == 4
        page.get_by_role("heading", name="Mara", exact=True).wait_for()
        capture(page, folder, "word-lookup")
        page.get_by_text("Translate", exact=True).first.tap(force=True)
        with page.expect_request("**/api/v2/books/*/word") as translation:
            page.get_by_text("Spanish", exact=True).first.tap(force=True)
        target = translation.value.post_data_json
        assert target["location"] == location and target["translateTo"] == "es" and not target["define"]
        assert target["operationId"] != payload["operationId"] and "sentence" not in target
        capture(page, folder, "word-translation")
        search = page.get_by_role("textbox", name="Find a language")
        search.wait_for()
        page.get_by_text("Define", exact=True).first.tap(force=True)
        # Define is shorter. Wait for the new layout before tapping the shifted tab,
        # otherwise the tap lands on the reader and correctly dismisses the sheet.
        search.wait_for(state="detached")
        page.get_by_text("Translate", exact=True).first.tap(force=True)
        search.wait_for()
        page.wait_for_timeout(450)

        def check_drawer(side, bottom):
            # Check the visible frame as well as the accessibility tree. An inset
            # applied outside the surface leaves a gap despite correct button bounds.
            viewport = page.viewport_size
            floor = viewport["height"] - bottom
            bounds = page.get_by_role("button", name="Save word", exact=True).bounding_box()
            assert bounds and side <= bounds["x"] and bounds["x"] + bounds["width"] <= viewport["width"] - side, bounds
            assert bounds["y"] + bounds["height"] <= floor, bounds
            png = b64encode(page.screenshot(scale="css")).decode("ascii")
            covered = page.evaluate("""async ([png, side, floor]) => {
                const image = new Image()
                image.src = "data:image/png;base64," + png
                await image.decode()
                const canvas = document.createElement("canvas")
                canvas.width = image.width
                canvas.height = image.height
                const ctx = canvas.getContext("2d")
                ctx.drawImage(image, 0, 0)
                const { width, height } = canvas
                const pixels = new Uint32Array(ctx.getImageData(0, 0, width, height).data.buffer)
                const surface = pixels[(floor - 5) * width + Math.floor(width / 2)]
                const row = (floor - 32) * width
                return pixels.subarray(floor * width).every(p => p === surface)
                    && pixels.subarray(row, row + side).every(p => p === surface)
                    && pixels.subarray(row + width - side, row + width).every(p => p === surface)
            }""", [png, side, floor])
            assert covered, f"Translate does not cover the safe area on {viewport}"
        check_drawer(0, 34)
        devtools.send("Emulation.setSafeAreaInsetsOverride", {"insets": {"left": 54, "right": 54, "bottom": 21}})
        page.set_viewport_size(dict(width=874, height=402))
        capture(page, folder, "word-translation-landscape")
        check_drawer(54, 21)
        devtools.send("Emulation.setSafeAreaInsetsOverride", {"insets": {"top": 54, "bottom": 34}})
        page.set_viewport_size(dict(width=402, height=874))
        capture(page, folder, "word-translation-return")
        check_drawer(0, 34)
        assert sum(r.url.endswith("/word") for r in writes) == 2
        assert not errors, errors
        for request in writes:
            suffix = request.url.split("/")[-1]
            assert "/intelligence/" not in request.url and suffix != "ask", suffix
            if suffix == "study":
                assert request.post_data_json["mode"] == "progress"
        print("Saved explanation passed • new session, Home, Notes and cited passage after disconnect", flush=True)
    finally:
        context.close()


def exercise_notes(browser, mode, folder, *, models=False):
    """Two distinct pairings. Only the Notes sample starts with a managed model catalog."""
    passage = PASSAGE if models else reader_approval.HIGHLIGHT
    destination = "notes-sample" if models else "companion-practice"
    label = "Sample B" if models else "Practice reader"
    def rollback(wp, reader, book):
        settings = wp.request("me/intelligence?book=" + book, session=reader)[0]
        assert settings.get("pairingAvailable") and not settings.get("highlightChoices")
        assert not wp.request("me/intelligence/devices", session=reader)[0]
        path = "books/" + book + "/intelligence/"
        wp.request(path + "run", body=body, session=reader, status=409)
        wp.request(path + "prepare", body=dict(original, operationId=str(uuid4())), session=reader, status=409)
        source = dict(original, choice="source", operationId=str(uuid4()))
        assert wp.request(path + "prepare", body=source, session=reader)[0]["destination"] == "source"
        assert wp.request("me/intelligence/usage", session=reader)[0] == usage
        assert wp.request("notebook", session=reader)[0]["notes"] == entries
        if models:
            reopen_saved_explanation(browser, wp, kept, folder)
            assert wp.request("me/intelligence/usage", session=reader)[0] == usage
            assert wp.request("notebook", session=reader)[0]["notes"] == entries
        print("Highlight rollback passed • source reading, note and receipt retained", flush=True)

    with preview(browser, False, highlight=not models, notes=models,
                 after_disable=rollback if mode == "allow" else None) as session:
        page, host, wp, reader, device, bridge = session
        assert not host.live and host.highlight != models and host.notes == models and bool(bridge) == models
        errors = []
        page.on("pageerror", lambda err: errors.append(err.name))
        page.wait_for_timeout(1600)
        shots = folder if mode == "allow" else None
        if models:
            assert page.evaluate("typeof window.wordperchUsage === 'undefined'")
            capture(page, shots, "start")
            with page.expect_response(bridge + "/account") as opened:
                page.mouse.click(645, 274)
            assert opened.value.ok
            capture(page, shots, "ready")
            linked = wp.request("me/intelligence/devices", session=reader)[0]
            assert len(linked) == 1 and linked[0]["kind"] == "notes-fixture"
            assert [c["label"] for c in linked[0]["choices"]] == ["Sample A", label]
            page.mouse.click(673, 230)
            page.wait_for_url(wp.origin + "/reader/#/notebook")
        capture(page, shots, "note")
        with page.expect_response("**/books/*/intelligence/run") as source:
            page.mouse.click(838, 324)
        assert source.value.ok
        capture(page, shots, "explain")
        if models and mode == "allow":
            source_ids = source.value.request.post_data_json
            # Opening a citation and returning must not prepare, run or fall back to legacy study.
            actions = []

            def track(result):
                suffix = result.url.split("/")[-1]
                if suffix == "prepare" and "/intelligence/" not in result.url:
                    actions.append(("open-book", result.status, None))
                elif suffix in ("restore", "run", "prepare", "study", "ask"):
                    actions.append((suffix, result.status, result.request.post_data_json))

            def return_to_answer(back, expected):
                # The URL changes before the restored answer is available. A personal
                # answer also restores its source first, so wait for the exact operation.
                try:
                    with page.expect_response(lambda r: r.url.endswith("/intelligence/restore")
                                              and r.request.post_data_json == expected) as restored:
                        back()
                except PlaywrightTimeout:
                    capture(page, folder, "return-timeout")
                    print("Return timed out", page.evaluate("location.hash.split('/')[1]"),
                          [(step, status, ids == expected) for step, status, ids in actions])
                    raise
                assert restored.value.ok
                page.wait_for_url(wp.origin + "/reader/#/notebook")
                if expected != source_ids:
                    page.get_by_role("heading", name="Your explanation", exact=True).wait_for()
                page.get_by_role("button", name="Read passage in chapter").first.wait_for()

            def button(name):
                return page.get_by_role("button", name=name, exact=True)

            def open_settings(name):
                actions.clear()
                with page.expect_response("**/api/v2/me/intelligence/devices") as devices:
                    button(name).click(force=True)
                page.wait_for_url(wp.origin + "/reader/#/settings/intelligence")
                button("Back to explanation").wait_for()
                button("End practice").wait_for()
                assert not actions
                return devices

            page.on("response", track)
            page.mouse.click(720, 631)
            page.wait_for_url(wp.origin + "/reader/#/reader/*")
            capture(page, shots, "source-reader")
            return_to_answer(page.go_back, source_ids)
            capture(page, shots, "source-return")
            assert actions == [("open-book", 200, None), ("restore", 200, source_ids)], [(a, b) for a, b, _ in actions]
            # Review setup without ever choosing a model or starting the separate approval.
            button("Sources only").click(force=True)
            capture(page, shots, "source-picker")
            open_settings("Models and privacy")
            capture(page, shots, "source-settings")
            return_to_answer(lambda: page.keyboard.press("Escape"), source_ids)
            capture(page, shots, "source-settings-return")
            assert actions == [("restore", 200, source_ids)]
            assert not wp.request("me/intelligence/usage", session=reader)[0]
            page.remove_listener("response", track)
        page.mouse.click(803, 530)
        if models:
            capture(page, shots, "models")
            page.mouse.click(616, 606)
            page.wait_for_timeout(380)
            page.mouse.click(620, 604)
            page.wait_for_timeout(380)
            page.mouse.click(729, 604)
            assert not wp.request("me/intelligence/devices", session=reader)[0][0].get("trial")
        capture(page, shots, "preview")
        # Chromium can evict the no-store preparation while the stream opens.
        # Observe the single fixture response before forwarding it to Compose.
        plans = []

        def observe_plan(route):
            response = route.fetch(max_redirects=0)
            assert response.ok
            plans.append(response.json())
            route.fulfill(response=response)

        page.route(wp.origin + "/api/v2/books/*/intelligence/prepare", observe_plan, times=1)
        with page.expect_response("**/books/*/intelligence/prepare") as prepared, \
                page.expect_response("**/books/*/intelligence/run") as run:
            page.mouse.click(844, 662 if models else 632)
        [plan] = plans
        assert plan["destination"] == destination and plan["model"] == label and plan["billing"] == "none"
        assert [x["quote"] for x in plan["preview"]["sources"]] == [passage] and not plan.get("includesNoteBody")
        original = prepared.value.request.post_data_json
        assert passage not in prepared.value.request.post_data and "Mara left it with Jory." not in prepared.value.request.post_data
        if models:
            assert original["choice"] == plan["modelId"] and original["choice"].startswith("notes-sample:")
            assert all(c["id"] not in original["choice"] for c in linked[0]["choices"])
        body = run.value.request.post_data_json
        assert body == {key: plan[key] for key in ("operationId", "preparationId")}
        capture(page, shots, "pending")
        line = host.receive()
        assert line.startswith("REVIEW ")
        review = json.loads(line[7:])
        assert review["passage"] == passage and review["model"] == label
        assert not review["live"] and pending(wp, reader, device, review)
        assert page.evaluate("typeof window.wpReview === 'undefined'")
        assert not wp.request("me/intelligence/usage", session=reader)[0]

        @contextmanager
        def interact(browser, request, live, highlight=False, *, flutter=False):
            assert not flutter
            assert highlight != models and not live and request == review
            with review_window(browser, request, live, highlight) as prompt:
                assert not prompt.context.cookies() and prompt.evaluate("!localStorage.length && !sessionStorage.length")
                prompt.on("pageerror", lambda err: errors.append(err.name))
                if mode == "allow":
                    for label, w, h in (("phone",402,874), ("landscape",874,402), ("tablet",1194,834),
                                        ("desktop",1440,900), ("compact",500,660)):
                        prompt.set_viewport_size({"width":w, "height":h})
                        capture(prompt, shots, "review-"+label)
                    prompt.mouse.click(340,534)
                elif mode == "decline":
                    prompt.keyboard.press("Enter")
                else:
                    with page.expect_response("**/intelligence/operations/*/cancel", timeout=7000) as stopped:
                        page.mouse.click(*((1065, 410) if mode == "cancel" else (645, 323)))
                    assert stopped.value.ok
                    assert stopped.value.json()["operation"] == plan["operationId"]
                    assert not pending(wp, reader, device, review)
                    # A late click in a stale window must never release this job.
                    prompt.mouse.click(340,534)
                prompt.wait_for_timeout(330)
                assert prompt.evaluate("window.wpReview.decision") is (mode != "decline")
                yield prompt

        with patch.object(reader_approval, "review_window", interact):
            reader_approval.prompt(browser, page, host, wp, reader, device, review)
        stage = host.receive()
        assert stage in ("FINISHED","STOPPED") and (mode != "allow" or stage == "FINISHED"), stage
        page.wait_for_timeout(1000)
        capture(page, folder, mode)
        op = wp.request("intelligence/operations/" + plan["operationId"], session=reader)[0]
        usage = wp.request("me/intelligence/usage", session=reader)[0]
        if mode == "allow":
            assert op["status"] == "completed" and len(usage) == 1
            assert usage[0]["destination"] == destination and usage[0]["state"] == "completed"
            with page.expect_response("**/books/*/intelligence/save") as saved:
                page.mouse.click(750,623 if models else 643)
            assert saved.value.ok and saved.value.request.post_data_json["operationId"] == plan["operationId"]
            note = saved.value.json()["noteId"]
            # A repeated save after an acknowledgment is lost must return the same note.
            path = saved.value.url.removeprefix(wp.origin + "/api/v2/")
            replay = wp.request(path, body=saved.value.request.post_data_json, session=reader)[0]
            assert replay["noteId"] == note
            entries = wp.request("notebook", session=reader)[0]["notes"]
            assert len(entries) == 2 and sum(row["id"] == note for row in entries) == 1
            kept = next(row for row in entries if row["id"] == note)
            citation = plan["preview"]["sources"][0]
            assert kept["quote"] == passage and kept["body"].endswith("\n\n#explanation")
            assert kept["href"] == f"{citation['href']}#{citation.get('start', 0)}"
            proposals = wp.request("notes/suggestions", session=reader)[0]
            assert not proposals.get("suggestions")
            capture(page, folder, "saved")
            if models:
                page.on("response", track)

                def follow(x, y, width, height, label):
                    actions.clear()
                    page.mouse.click(x, y)
                    page.wait_for_url(wp.origin + "/reader/#/reader/*")
                    page.set_viewport_size({"width": width, "height": height})
                    capture(page, folder, label)
                    back = (lambda: page.mouse.click(31, 30)) if width == 390 else page.go_back
                    return_to_answer(back, body)
                    capture(page, folder, label + "-return")
                    expected = [("open-book", 200, None), ("restore", 200, source_ids), ("restore", 200, body)]
                    assert actions == expected, [(a, b) for a, b, _ in actions]

                follow(610, 623, 390, 844, "citation-phone")
                page.set_viewport_size({"width": 844, "height": 390})
                capture(page, folder, "citation-landscape-return")
                page.set_viewport_size({"width": 390, "height": 844})
                page.wait_for_timeout(400)
                assert len(actions) == 3
                follow(86, 461, 1194, 834, "citation")
                # Losing access to the library is different from an expired grant.
                # Fail each retrieval once, then allow only the same identifiers.
                open_settings("Practice settings")
                missing = [source_ids, body]

                def outage(route):
                    if missing and route.request.post_data_json == missing[0]:
                        missing.pop(0)
                        route.fulfill(status=503, json={"code": "upstream_unavailable"})
                    else:
                        route.fallback()

                page.route("**/intelligence/restore", outage)
                button("Back to explanation").click(force=True)
                button("Restore review").wait_for()
                capture(page, folder, "library-outage")
                assert actions == [("restore", 503, source_ids)]
                button("Restore review").click(force=True)
                button("Restore explanation").wait_for()
                capture(page, folder, "answer-outage")
                assert not missing and actions[1:] == [("restore", 200, source_ids), ("restore", 503, body)]
                page.unroute("**/intelligence/restore", outage)
                return_to_answer(lambda: button("Restore explanation").click(force=True), body)
                assert len(actions) == 4 and actions[-1] == ("restore", 200, body)
                capture(page, folder, "library-recovered")
                for width, height, screen in [(390, 844, "phone"), (844, 390, "landscape"), (1194, 834, "tablet")]:
                    devices = open_settings("Practice settings")
                    page.set_viewport_size({"width": width, "height": height})
                    capture(page, folder, "settings-" + screen)
                    if screen == "tablet":
                        break
                    back = page.go_back if screen == "landscape" else lambda: button("Back to explanation").click(force=True)
                    return_to_answer(back, body)
                    capture(page, folder, "settings-return-" + screen)
                    assert actions == [("restore", 200, source_ids), ("restore", 200, body)]
                    page.set_viewport_size({"width":1194, "height":834})
                    page.wait_for_timeout(400)
                assert wp.request("me/intelligence/usage", session=reader)[0] == usage
                assert wp.request("notebook", session=reader)[0]["notes"] == entries
                page.remove_listener("response", track)
            else:
                page.set_viewport_size({"width":1440, "height":900})
                with page.expect_response("**/api/v2/me/intelligence"):
                    page.goto(wp.origin + "/reader/#/settings/intelligence")
                connector = page.get_by_role("button", name="Try the connector")
                connector.wait_for()
                capture(page, folder, "practice-device")
                with page.expect_response("**/api/v2/me/intelligence/devices", timeout=6000) as devices:
                    connector.click(force=True)
            # Chromium can discard the no-store body immediately after Compose reads it.
            assert devices.value.ok and "no-store" in devices.value.headers.get("cache-control", "")
            device_state = wp.request("me/intelligence/devices", session=reader)[0]
            assert len(device_state) == 1 and device_state[0]["closed"]
            assert not device_state[0].get("choices") and not device_state[0].get("trial")
            capture(page, folder, "ended")
            if models:
                with page.expect_response(bridge + "/account") as revoked:
                    button("End practice").click(force=True)
                assert revoked.value.ok and revoked.value.request.post_data_json["action"] == "REVOKE"
                assert not wp.request("me/intelligence/devices", session=reader)[0]
                assert wp.request("notebook", session=reader)[0]["notes"] == entries
                capture(page, folder, "revoked")
                # A removed personal connection cannot replay its answer. The underlying
                # source and the separate, deliberately saved note are still the reader's.
                actions.clear()
                page.on("response", track)
                button("Back to explanation").click(force=True)
                page.get_by_role("heading", name="Explanation unavailable", exact=True).wait_for()
                capture(page, folder, "revoked-return")
                assert not button("Restore explanation").count()
                assert actions == [("restore", 200, source_ids), ("restore", 409, body)], [(a,b) for a,b,_ in actions]
                button("Done").click(force=True)
                button("Sources only").wait_for()
                capture(page, folder, "revoked-source")
                assert len(actions) == 2 and wp.request("me/intelligence/usage", session=reader)[0] == usage
                assert wp.request("notebook", session=reader)[0]["notes"] == entries
                page.remove_listener("response", track)
        else:
            assert op["status"] in ("cancelled", "failed", "declined") and not usage, op["status"]
        assert not errors
        print("Notes model selection passed •" if models else "Notes highlight passed •", mode, flush=True)


def exercise_companion(browser, mode, folder):
    """A paired TV or a second reader can ask for only the synthetic, free sample."""
    with preview(browser, False, companion=True) as (page, host, wp, reader, device, bridge):
        page.wait_for_timeout(2100)
        with page.expect_response(bridge + "/account") as connected:
            page.mouse.click(645, 252)
        assert reader_approval.starts_companion(connected.value, bridge)
        page.wait_for_timeout(1200)
        assert not wp.request("me/intelligence", session=reader)[0].get("companionPractice")
        remote = mode in ("reader", "cancel", "leave", "close")
        screen = "Reader" if remote else "TV"
        base = ("" if remote else "display/") + "intelligence/companion"
        if remote:
            phone, second = reader_approval.companion_reader(browser, host, wp, reader, device)
            requester = second
            phone.wait_for_timeout(1500)
            capture(phone, folder, "reader-start")
            with phone.expect_response("**/api/v2/" + base) as started:
                phone.mouse.click(200, 296)
            assert started.value.ok
            handoff = started.value.json()
            capture(phone, folder, "reader-code")
        else:
            _, second = wp.request("auth/kavita", body={"key":"synthetic-reader"})
            pair = wp.request("pairings", body={"name": "Fixture TV"}, status=201)[0]
            wp.request(f"pairings/{pair['id']}/approve", body={"code":pair["code"]}, session=reader, status=204)
            _, requester = wp.request(f"pairings/{pair['id']}/exchange", body={"proof":pair["proof"]})
            assert wp.request("display/intelligence", session=requester)[0]["companionPractice"]
            # The display cannot submit a passage or nominate a plan/model.
            for field in ("model", "passage", "provider", "device"):
                wp.request(base, session=requester, body={"operation":str(uuid4()), field:"refuse"}, status=400)
            handoff = wp.request(base, session=requester, body={"operation":str(uuid4())})[0]
        assert set(handoff) <= {"operation", "target", "code", "status", "answer"}
        assert handoff["target"] == screen and len(handoff["code"]) == 6
        operation = handoff["operation"]
        path = base + "/" + operation
        wp.request("intelligence/companion/" + operation, session=reader, status=409)
        wp.request("intelligence/companion/review", body={"operation":operation, "code":handoff["code"]},
                   session=second, status=409)
        page.bring_to_front()
        page.wait_for_timeout(2300)
        capture(page, folder, screen + "-offer")
        with page.expect_response("**/api/v2/intelligence/companion/review") as accepted:
            page.mouse.click(608, 396)
        assert accepted.value.status == 204
        assert accepted.value.request.post_data_json["operation"] == operation
        line = host.receive()
        assert line.startswith("REVIEW ")
        review = json.loads(line[7:])
        assert review["requester"] == screen + " " + handoff["code"] and not review["live"]
        assert not pending(wp, reader, device, dict(review, requester="TV 000000"))
        assert not pending(wp, reader, device, {k:v for k,v in review.items() if k != "requester"})
        assert not wp.request("me/intelligence/devices", session=second)[0]
        assert review["passage"] == PASSAGE
        assert pending(wp, reader, device, review)

        @contextmanager
        def interact(browser, request, live, highlight=False, *, flutter=False):
            assert not flutter
            assert not live and not highlight
            with review_window(browser, request, live) as prompt:
                capture(prompt, folder, screen + "-confirm")
                if mode in ("cancel", "leave"):
                    phone.bring_to_front()
                    with phone.expect_response("**/api/v2/" + path + "/cancel") as cancelled:
                        if mode == "cancel":
                            phone.mouse.click(200, 277)
                        else:
                            phone.mouse.click(28, 30)
                    assert cancelled.value.ok
                    assert not pending(wp, reader, device, review)
                elif mode == "close":
                    phone.close()
                    assert not pending(wp, reader, device, review)
                elif mode == "revoke":
                    wp.request("display", session=requester, method="DELETE", status=204)
                    assert not pending(wp, reader, device, review)
                elif mode == "decline":
                    prompt.keyboard.press("Enter")
                else:
                    prompt.mouse.click(340, 534)
                    prompt.wait_for_timeout(300)
                    assert prompt.evaluate("window.wpReview.decision") is True
                yield prompt

        with patch.object(reader_approval, "review_window", interact):
            reader_approval.prompt(browser, page, host, wp, reader, device, review)
        stage = host.receive()
        assert stage in ("STOPPED", "FINISHED")
        page.wait_for_timeout(2300)
        capture(page, folder, screen + "-owner-" + mode)
        owner = wp.request("me/intelligence/devices", session=reader)[0][0]
        assert not owner["trial"].get("answer") and not (owner.get("handoff") or {}).get("answer")
        if mode in ("revoke", "close"):
            wp.request(path, session=requester, status=401)
        else:
            result = wp.request(path, session=requester)[0]
            assert set(result) <= {"operation", "target", "code", "status", "answer"}
            if mode in ("allow", "reader"):
                assert result["status"] == "completed"
                assert review["model"] == "Sample A"
                assert result["answer"] == "Mara left Jory with the iron key by the river."
            else:
                assert result["status"] in ("declined", "cancelled") and not result.get("answer")
        assert not wp.request("me/intelligence/usage", session=reader)[0]
        if mode != "close":
            assert not wp.request("me/intelligence/devices", session=second)[0]
        if remote:
            if not phone.is_closed():
                capture(phone, folder, "reader-" + mode)
            phone.context.close()
        print("Companion sample passed •", screen, mode, flush=True)


if __name__ == "__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--screens",type=Path)
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--highlight", action="store_true")
    group.add_argument("--companion", action="store_true")
    group.add_argument("--notes", action="store_true")
    parser.add_argument("--case")
    args=parser.parse_args()
    os.umask(0o077)
    if args.screens:
        args.screens.mkdir(mode=0o700,parents=True,exist_ok=True)
    with sync_playwright() as play:
        browser = play.chromium.launch(executable_path=shutil.which("chromium"),
            args=["--disable-background-networking","--enable-unsafe-swiftshader"])
        try:
            check_usage_link(browser, args.notes)
            cases = ["allow","decline","cancel","leave"] if args.highlight or args.notes else ["allow","decline","escape","close","cancel","revoke"]
            if args.companion:
                cases = ["allow", "reader", "decline", "cancel", "leave", "revoke", "close"]
            if args.case and args.case not in cases:
                parser.error("Choose one of " + ", ".join(cases))
            for mode in ([args.case] if args.case else cases):
                if args.companion:
                    exercise_companion(browser, mode, args.screens)
                elif args.highlight or args.notes:
                    exercise_notes(browser, mode, args.screens, models=args.notes)
                else:
                    exercise(browser, mode, args.screens)
        finally:
            browser.close()
