"""Disposable WordPerch/Kavita and a pinned local-only Ollama smoke."""
import os
import json
import subprocess
from time import monotonic, sleep, time
from urllib.parse import urlencode
from uuid import uuid4

import kavita_contract as fixture


def check(wp, edition_id, reader, other, owner, reader_key):
    api = "editions/" + edition_id
    href = "chapter-1.xhtml"
    question = api + "/study-prompt"
    assert wp.request("reader/local-provider", status=401)[0]["code"] == "sign_in_required"
    grants = "admin/local-provider/grants"
    reader_id = wp.request("me", session=reader)[0]["id"]
    decision = f"{grants}/{reader_id}"
    assert wp.request("reader/local-provider", session=reader)[0]["reason"] == "provider_grant_required"
    assert wp.request(grants, session=reader, status=403)[0]["code"] == "owner_required"
    assert wp.request(decision, session=reader, method="PUT", body={"allowed": True}, status=403)[0]["code"] == "owner_required"
    assert wp.request(question, session=reader, body={"href": href, "consent": True}, status=403)[0]["code"] == "provider_grant_required"
    subprocess.run(["node", str(fixture.ROOT / "tests/integration/provider_grants_browser.mjs")], text=True,
                   input=json.dumps([wp.origin + "/reader/", owner]), check=True, timeout=20)
    assert wp.request(decision, session=owner, method="PUT", body={"allowed": True})[0]["allowed"]
    assert next(item for item in wp.request(grants, session=owner)[0] if item["id"] == reader_id)["allowed"]
    assert wp.request("reader/local-provider", session=reader)[0]["ready"]
    assert wp.request(question, session=reader, body={"href": href, "consent": False}, status=403)[0]["code"] == "study_prompt_consent_required"
    assert wp.request(question, session=reader, body={"href": href, "consent": True}, status=409)[0]["code"] == "study_prompt_needs_reading"
    assert wp.request(question, session=other, body={"href": href, "consent": True}, status=404)
    later = "chapter-3.xhtml"
    skipped, _ = wp.request(api + "/read-ranges/writer", session=reader,
                             body={"href": later, "offset": 0, "baseRevision": 0})
    sleep(0.5)
    wp.request(api + "/read-ranges", session=reader, body={
        "epoch": skipped["epoch"], "sequence": 1, "end": 14, "operationId": str(uuid4()),
    })
    assert wp.request(question, session=reader, body={"href": later, "consent": True}, status=409)[0]["code"] == "study_prompt_needs_reading"
    wp.request(api + "/read-ranges/writer/" + skipped["epoch"], session=reader, method="DELETE", status=204)
    lease, _ = wp.request(api + "/read-ranges/writer", session=reader,
                          body={"href": href, "offset": 0, "baseRevision": 0})
    sleep(0.75)
    wp.request(api + "/read-ranges", session=reader, body={
        "epoch": lease["epoch"], "sequence": 1, "end": 40, "operationId": str(uuid4()),
    })
    prompt, _ = wp.request(question, session=reader, body={"href": href, "consent": True}, timeout=45)
    chapter = "A📖 red bird\n\nThe bell rang. Don’t turn."
    units = chapter.encode("utf-16-le")
    assert prompt["href"] == href and prompt["question"].endswith("?")
    assert units[prompt["start"] * 2:prompt["end"] * 2].decode("utf-16-le") == prompt["quote"]
    queued = api + "/study-jobs"
    arguments = {"href": href, "consent": True, "operationId": str(uuid4())}
    started, _ = wp.request(queued, session=reader, body=arguments, status=202)
    job = queued + "/" + started["id"]
    assert wp.request(queued, session=reader, body=arguments, status=202)[0]["id"] == started["id"]
    wp.request(job, session=other, status=404)
    deadline = monotonic() + 45
    while True:
        completed, _ = wp.request(job, session=reader)
        if completed["state"] == "succeeded":
            result = completed["result"]
            assert units[result["start"] * 2:result["end"] * 2].decode("utf-16-le") == result["quote"]
            break
        assert completed["state"] in ("queued", "running") and monotonic() < deadline, completed["state"]
        sleep(0.5)
    notes = api + "/study-notes"
    assert wp.request(notes, session=reader)[0] == []
    wp.request(notes, session=other, status=404)
    saved, _ = wp.request(notes, session=reader, body={"jobId": started["id"]})
    assert saved["quote"] == completed["result"]["quote"] and saved["start"] == completed["result"]["start"]
    assert wp.request(notes, session=reader, body={"jobId": started["id"]})[0] == saved
    assert wp.request(notes, session=reader)[0] == [saved]
    note = notes + "/" + saved["id"]
    edit = {"operationId": str(uuid4()), "revision": 1, "reflection": "The bell changes the pace."}
    wp.request(note + "/revisions", session=other, body=edit, status=404)
    wp.request(note + "/history", session=other, status=404)
    wp.request(note + "/markdown", session=other, status=404)
    wp.request(note + "/revisions", session=reader, body=edit, extra_headers={"Origin": "https://untrusted.example"}, status=403)
    edited, _ = wp.request(note + "/revisions", session=reader, body=edit)
    assert edited["revision"] == 2 and edited["quote"] == saved["quote"] and edited["href"] == saved["href"]
    assert wp.request(note + "/revisions", session=reader, body=edit)[0] == edited
    assert wp.request(note + "/revisions", session=reader, body={**edit, "reflection": "Changed replay"}, status=409)[0]["code"] == "operation_reused"
    stale = {**edit, "operationId": str(uuid4()), "reflection": "A competing reflection"}
    assert wp.request(note + "/revisions", session=reader, body=stale, status=409)[0]["code"] == "study_note_changed"
    markdown, headers = wp.request(note + "/markdown", session=reader, binary=True)
    assert headers["Cache-Control"] == "no-store" and headers["Content-Type"].startswith("text/markdown")
    assert "wordperch_revision: 2" in markdown.decode() and edit["reflection"] in markdown.decode()
    restored, _ = wp.request(note + "/revisions", session=reader, body={
        "revision": 2, "operationId": str(uuid4()), "restoreRevision": 1,
    })
    assert restored["revision"] == 3 and restored.get("reflection", "") == ""
    history, _ = wp.request(note + "/history", session=reader)
    assert [item["revision"] for item in history] == [3, 2, 1]
    assert history[0]["restoredFrom"] == 1 and history[1]["reflection"] == edit["reflection"]
    assert wp.request(notes, session=reader)[0] == [restored]
    pending_schedule = {**arguments, "operationId": str(uuid4()), "runAt": int(time()) + 60}
    assert wp.request(queued, session=reader, body=pending_schedule, status=403)[0]["code"] == "study_schedule_grant_required"
    assert wp.request(decision, session=owner, method="PUT", body={"allowed": True, "canSchedule": True})[0]["canSchedule"]
    assert wp.request("reader/local-provider", session=reader)[0]["canSchedule"]
    scheduled_cancellation = wp.request(queued, session=reader, body=pending_schedule, status=202)[0]
    assert wp.request(decision, session=owner, method="PUT", body={"allowed": True, "canSchedule": False})[0]["allowed"]
    assert wp.request(queued + "/" + scheduled_cancellation["id"], session=reader)[0]["state"] == "cancelled"
    assert wp.request(decision, session=owner, method="PUT", body={"allowed": True, "canSchedule": True})[0]["canSchedule"]
    wp.request(queued, session=reader, body={**arguments, "operationId": str(uuid4()), "runAt": int(time()) - 1}, status=422)
    wp.request(queued, session=reader, body={**arguments, "operationId": str(uuid4()), "runAt": int(time()) + 31 * 86400}, status=422)
    _, scheduler = wp.request("auth/kavita", body={"key": reader_key})
    scheduled_input = {**arguments, "operationId": str(uuid4()), "runAt": int(time()) + 7}
    scheduled, _ = wp.request(queued, session=scheduler, body=scheduled_input, status=202)
    scheduled_job = queued + "/" + scheduled["id"]
    latest = queued + "?" + urlencode({"href": href})
    assert scheduled["runAt"] == scheduled_input["runAt"] and scheduled["state"] == "queued"
    assert wp.request(queued, session=reader, body=scheduled_input, status=202)[0]["id"] == scheduled["id"]
    assert wp.request(scheduled_job, session=reader)[0]["state"] == "queued"
    wp.request(scheduled_job, session=other, status=404)
    wp.request(api + "/read-ranges/writer/" + lease["epoch"], session=reader, method="DELETE", status=204)
    wp.request("auth/logout", session=scheduler, body={}, status=204)
    wp.request(scheduled_job, session=scheduler, status=401)
    assert wp.request(latest, session=reader)[0]["id"] == scheduled["id"]
    wp.request(latest, session=other, status=404)
    deadline = monotonic() + 40
    while True:
        scheduled_result, _ = wp.request(scheduled_job, session=reader)
        if scheduled_result["state"] == "succeeded":
            assert scheduled_result["result"]["quote"] in chapter
            assert wp.request(latest, session=reader)[0] == scheduled_result
            break
        assert scheduled_result["state"] in ("queued", "running") and monotonic() < deadline, scheduled_result
        sleep(.5)
    next_job, _ = wp.request(queued, session=reader, status=202, body={**arguments, "operationId": str(uuid4())})
    cancelled, _ = wp.request(queued + "/" + next_job["id"], session=reader, method="DELETE")
    assert cancelled["state"] == "cancelled"
    pending, _ = wp.request(queued, session=reader, status=202, body={**arguments, "operationId": str(uuid4())})
    assert not wp.request(decision, session=owner, method="PUT", body={"allowed": False})[0]["allowed"]
    assert wp.request(queued + "/" + pending["id"], session=reader)[0]["state"] == "cancelled"
    assert wp.request(question, session=reader, body={"href": href, "consent": True}, status=403)[0]["code"] == "provider_grant_required"
    assert wp.request(notes, session=reader)[0] == [restored]
    print("Grounded local study question passed with isolated reader, explicit consent and verified UTF-16 citation.")


if __name__ == "__main__":
    if not os.environ.get("WORDPERCH_LOCAL_OLLAMA_MODEL") or not os.environ.get("WORDPERCH_LOCAL_OLLAMA_DIGEST"):
        raise SystemExit("Set WORDPERCH_LOCAL_OLLAMA_MODEL and WORDPERCH_LOCAL_OLLAMA_DIGEST.")
    fixture.study_prompt_probe = check
    fixture.run(True, False, False, False)
