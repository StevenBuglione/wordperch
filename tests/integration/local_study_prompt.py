"""Disposable WordPerch/Kavita and a pinned local-only Ollama smoke."""
import os
from time import sleep
from uuid import uuid4

import kavita_contract as fixture


def check(wp, edition_id, reader, other):
    api = "editions/" + edition_id
    href = "chapter-1.xhtml"
    question = api + "/study-prompt"
    assert wp.request("reader/local-provider", status=401)[0]["code"] == "sign_in_required"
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
    wp.request(api + "/read-ranges/writer/" + lease["epoch"], session=reader, method="DELETE", status=204)
    print("Grounded local study question passed with isolated reader, explicit consent and verified UTF-16 citation.")


if __name__ == "__main__":
    if not os.environ.get("WORDPERCH_LOCAL_OLLAMA_MODEL") or not os.environ.get("WORDPERCH_LOCAL_OLLAMA_DIGEST"):
        raise SystemExit("Set WORDPERCH_LOCAL_OLLAMA_MODEL and WORDPERCH_LOCAL_OLLAMA_DIGEST.")
    fixture.study_prompt_probe = check
    fixture.run(True, False, False, False)
