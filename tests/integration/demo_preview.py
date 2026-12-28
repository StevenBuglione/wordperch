"""Exercise the isolated demo, including expiration. Pass a locally built bundle and a folder of pinned texts."""
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools/dev"))
import sealed_tests  # noqa: E402,F401

import asyncio
import runpy
import tempfile
from aiohttp import ClientSession, CookieJar, web


async def verify(bundle, cache):
    demo = runpy.run_path(str(ROOT / "tools/dev/demo"))
    with tempfile.TemporaryDirectory() as scratch:
        root = Path(scratch)
        manifest = demo["place"].unpack(bundle, root / "app")
        demo["make"](cache, root / "books")
        service = demo["Demo"](root, manifest["build"], 0)
        app = web.Application()
        app.cleanup_ctx.append(service.cleanup)
        app.router.add_route("*", "/{path:.*}", service.handle)
        runner = web.AppRunner(app)
        await runner.setup()
        try:
            await web.TCPSite(runner, "127.0.0.1", 0).start()
            service.host = f"127.0.0.1:{runner.addresses[0][1]}"
            origin = "http://" + service.host
            async with ClientSession(origin, cookie_jar=CookieJar(unsafe=True)) as a, ClientSession(
                origin, cookie_jar=CookieJar(unsafe=True)
            ) as b:
                assert (await a.get("/api/v2/me")).status == 401
                assert (await a.post("/start", headers={"Origin": "https://example.org"})).status == 403
                ids = set()
                for client in (a, b):
                    async with client.post("/start", headers={"Origin": origin}) as reply:
                        assert reply.status == 200 and reply.url.path == "/reader/"
                    ids.add((await (await client.get("/api/v2/me")).json())["id"])
                    books = await (await client.get("/api/v2/books")).json()
                    assert len(books["books"]) == 3
                    assert (await client.get("/api/v2/admin/overview")).status == 403
                    assert (await client.post("/api/v2/me/ai/tasks", json={})).status == 403
                assert len(ids) == 2 and len(service.guests) == 2
                guest = next(iter(service.guests.values()))
                guest.expires = 0
                assert (await a.get("/api/v2/me")).status == 401
                await asyncio.sleep(6)
                assert len(service.guests) == 1
                assert (await b.get("/api/v2/me")).status == 200
        finally:
            await runner.cleanup()


if __name__ == "__main__":
    asyncio.run(verify(Path(sys.argv[1]), Path(sys.argv[2])))
