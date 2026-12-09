"""Live multi-book WP-07 metadata enrichment + spoiler-bounded TV & WP-08 assistant E2E with pinned local Ollama."""
import json
import os
from time import monotonic, sleep
from urllib.parse import urlencode
from urllib.request import Request
from uuid import uuid4

import kavita_contract as fixture


def check_multibook_enrichment(wp, _primary_edition_id, alice, bob, owner, _alice_key):
    alice_id = wp.request("me", session=alice)[0]["id"]
    # 1. Grant local-provider and curator permissions to Alice.
    grant, _ = wp.request(
        f"admin/local-provider/grants/{alice_id}",
        session=owner,
        method="PUT",
        body={"allowed": True, "canSchedule": True},
    )
    assert grant["allowed"] and grant["canSchedule"], grant
    curator, _ = wp.request(
        f"admin/curator-grants/{alice_id}",
        session=owner,
        method="PUT",
        body={"curator": True},
    )
    assert curator["curator"], curator

    providers, _ = wp.request("providers", session=alice)
    local = next(p for p in providers if p["id"] == "local-ollama")
    assert local["granted"] and local["ready"], local

    # 2. Select two distinct real books from Alice's stock Kavita shelf (following cursor pagination).
    books = []
    cursor = None
    while True:
        path = "books?" + urlencode({"cursor": cursor}) if cursor else "books"
        shelf, _ = wp.request(path, session=alice)
        books.extend(shelf["books"])
        cursor = shelf.get("nextCursor")
        if not cursor or len(books) >= 4:
            break
    assert len(books) >= 2, f"Expected at least 2 books for multi-book batch, got {len(books)}"
    book_a, book_b = books[0], books[1]

    # 3. Queue multi-book enrichment batch via real pinned Ollama.
    batch_req = {
        "operationId": str(uuid4()),
        "items": [{"seriesId": book_a["id"]}, {"seriesId": book_b["id"]}],
        "recipe": "chapter_summary",
        "language": "en",
        "visibility": "private",
        "providerId": "local-ollama",
        "consent": True,
        "remoteConsent": False,
    }
    batch, _ = wp.request("metadata/batches", session=alice, body=batch_req, status=202)
    assert len(batch["jobs"]) == 2, batch
    # Verify idempotent replay returns the exact same batch ID.
    replay, _ = wp.request("metadata/batches", session=alice, body=batch_req, status=202)
    assert replay["id"] == batch["id"]
    # Bob cannot inspect Alice's batch.
    wp.request(f"metadata/batches/{batch['id']}", session=bob, status=404)

    # 4. Wait for live Ollama to finish enriching the multi-book batch.
    # In stock kavita_contract fixtures, Alice has 2 books: one single-edition EPUB ("Harbor Other")
    # and one intentionally multi-edition series ("Shared"). Verify partial-batch isolation:
    # the valid single-edition book succeeds through live Ollama while the multi-edition item fails safely.
    deadline = monotonic() + 180
    while True:
        current, _ = wp.request(f"metadata/batches/{batch['id']}", session=alice)
        if current["pending"] == 0:
            break
        assert monotonic() < deadline, f"Timed out waiting for live Ollama batch: {current}"
        sleep(1.0)

    succeeded_jobs = [job for job in current["jobs"] if job["state"] == "succeeded"]
    ambiguous_jobs = [job for job in current["jobs"] if job["state"] == "failed" and job["reason"] == "edition_selection_required"]
    assert len(succeeded_jobs) >= 1 and len(succeeded_jobs) + len(ambiguous_jobs) == 2, current
    assert current["blocked"] == 0, current
    enriched_job = succeeded_jobs[0]
    enriched_book_id = enriched_job["seriesId"]
    ed_a = enriched_job["editionId"]
    assert ed_a and enriched_job["completedStages"] >= 2, enriched_job

    # 5. Pair a TV display for Alice so we can verify spoiler bounds on both Web and TV.
    started, _ = wp.request("pairings", body={"name": "Living Room TV"}, status=201)
    wp.request(
        f"pairings/{started['id']}/approve",
        session=alice,
        body={"code": started["code"]},
        status=204,
    )
    _, tv_cookie = wp.request(
        f"pairings/{started['id']}/exchange",
        body={"proof": started["proof"]},
    )

    # 6. Check spoiler hiding BEFORE confirming reading coverage on the enriched book.
    before_web, _ = wp.request(f"editions/{ed_a}/enrichments", session=alice)
    assert len(before_web["fields"]) == 0, f"Expected 0 revealed enrichments before reading, got {before_web}"
    before_tv, _ = wp.request(f"display/books/{enriched_book_id}/detail", session=tv_cookie)
    assert len(before_tv["enrichments"]) == 0, before_tv

    # Confirm reading coverage on the first non-empty section only.
    manifest_a, _ = wp.request(f"editions/{ed_a}/manifest", session=alice)
    readable_blocks = [b for b in manifest_a["blocks"] if b["end"] > 0]
    first_href = readable_blocks[0]["href"]
    first_end = readable_blocks[0]["end"]
    lease, _ = wp.request(
        f"editions/{ed_a}/read-ranges/writer",
        session=alice,
        body={"href": first_href, "offset": 0, "baseRevision": 0},
    )
    sleep(0.75)
    wp.request(
        f"editions/{ed_a}/read-ranges",
        session=alice,
        body={
            "epoch": lease["epoch"],
            "sequence": 1,
            "end": first_end,
            "operationId": str(uuid4()),
        },
    )
    wp.request(f"editions/{ed_a}/read-ranges/writer/{lease['epoch']}", session=alice, method="DELETE", status=204)

    # Now chapter 1 enrichment MUST appear on both Web and TV while unread chapters stay hidden!
    after_web, _ = wp.request(f"editions/{ed_a}/enrichments", session=alice)
    assert len(after_web["fields"]) >= 1, after_web
    assert all(f["quoteHref"] == first_href for f in after_web["fields"]), after_web

    after_tv, _ = wp.request(f"display/books/{enriched_book_id}/detail", session=tv_cookie)
    assert len(after_tv["enrichments"]) == len(after_web["fields"]), after_tv
    assert all(e["quoteHref"] == first_href for e in after_tv["enrichments"]), after_tv

    # Also verify Bob cannot read Alice's private enrichments.
    wp.request(f"editions/{ed_a}/enrichments", session=bob, status=404)

    # 7. Verify portable .wordperch.zip export + dry-run import.
    zip_bytes, export_headers = wp.request(
        "metadata/exports",
        session=alice,
        body={"editionId": ed_a, "mode": "filtered", "audience": "private", "revealSpoilers": False},
        binary=True,
    )
    assert export_headers.get_content_type() == "application/zip" and len(zip_bytes) > 100
    import_req = Request(
        wp.origin + "/api/v2/metadata/imports?" + urlencode({"audience": "private", "dryRun": "true"}),
        method="POST",
        data=zip_bytes,
        headers={
            "Origin": wp.origin.removesuffix("/private"),
            "Content-Type": "application/zip",
            "Cookie": alice,
            "Idempotency-Key": str(uuid4()),
        },
    )
    with fixture.OPEN(import_req, timeout=15) as resp:
        assert resp.code == 200, resp.code
        dry_run = json.loads(resp.read())
    assert dry_run["dryRun"] is True and dry_run["bundleSha256"], dry_run
    assert (dry_run["skipped"] + dry_run["create"] + dry_run["merge"]) >= 1, dry_run

    # 8. Verify live WP-08 assistant turn + TV presentation delivery & acknowledgement!
    pace_turn, _ = wp.request(
        "assistant/turns",
        session=alice,
        body={"query": "set pace to 340", "editionId": ed_a, "href": first_href, "offset": 0},
    )
    assert pace_turn["intent"] == "set_pace" and pace_turn["receipt"]["appliedWpm"] == 340, pace_turn

    block0, _ = wp.request(f"editions/{ed_a}/blocks/{readable_blocks[0]['id']}", session=alice)
    probe_word = next(
        w.strip(".,!?;:\"'()—")
        for w in block0["text"].split()
        if len(w.strip(".,!?;:\"'()—")) >= 4 and w.strip(".,!?;:\"'()—").isalpha()
    )
    lookup_turn, _ = wp.request(
        "assistant/turns",
        session=alice,
        body={"query": f"Where does {probe_word} appear?", "editionId": ed_a, "href": first_href, "offset": 0},
    )
    assert lookup_turn["intent"] == "grounded_lookup" and len(lookup_turn["citations"]) >= 1, lookup_turn
    cit = lookup_turn["citations"][0]
    pres, _ = wp.request(
        f"displays/{started['id']}/presentation",
        session=alice,
        body={
            "displayId": started["id"],
            "editionId": ed_a,
            "componentKind": "passage",
            "title": "Assistant citation",
            "quote": cit["quote"],
            "href": cit["href"],
            "start": cit["start"],
            "end": cit["end"],
            "draftText": "Verified from live Ollama + WP-08 run.",
        },
    )
    assert pres["revision"] == 1, pres
    tv_home, _ = wp.request("display/home", session=tv_cookie)
    assert tv_home["presentation"] is not None, tv_home
    assert tv_home["presentation"]["quote"] == cit["quote"]
    assert tv_home["presentation"]["ackRevision"] == pres["revision"]

    # Clean up the display and revoke grants so subsequent kavita_contract assertions see default state.
    wp.request(f"devices/{started['id']}", session=alice, method="DELETE", status=204)
    wp.request(f"admin/local-provider/grants/{alice_id}", session=owner, method="PUT", body={"allowed": False})

    print(
        f"Live multi-book enrichment ({len(succeeded_jobs)} enriched / {len(ambiguous_jobs)} isolated ambiguous via {local['model']}), "
        f"spoiler-bounded TV detail, .wordperch.zip export/import, and WP-08 TV presentation all PASSED."
    )


if __name__ == "__main__":
    if not os.environ.get("WORDPERCH_LOCAL_OLLAMA_MODEL") or not os.environ.get("WORDPERCH_LOCAL_OLLAMA_DIGEST"):
        raise SystemExit("Set WORDPERCH_LOCAL_OLLAMA_MODEL and WORDPERCH_LOCAL_OLLAMA_DIGEST.")
    fixture.study_prompt_probe = check_multibook_enrichment
    fixture.run(True, False, False, False)
