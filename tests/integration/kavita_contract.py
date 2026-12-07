"""Test a new, disposable stock Kavita container through its public HTTP API."""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path
from secrets import token_urlsafe
import subprocess
from tempfile import TemporaryDirectory
from time import monotonic, sleep
from urllib.error import HTTPError, URLError
from urllib.parse import parse_qs, urlencode, urlsplit
from urllib.request import HTTPRedirectHandler, ProxyHandler, Request, build_opener

ROOT = Path(__file__).resolve().parents[2]
FIXTURES = ROOT / "fixtures/v2"
PIN = json.loads((FIXTURES / "kavita-image.json").read_text())
IMAGE = PIN["repository"] + "@" + PIN["indexDigest"]


class NoRedirects(HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


OPEN = build_opener(ProxyHandler({}), NoRedirects()).open


def docker(*args):
    return subprocess.check_output(["docker", *args], text=True).strip()


class Kavita:
    def __init__(self, port):
        self.origin = f"http://127.0.0.1:{port}"

    def call(self, path, *, method=None, body=None, auth=None, key=None, status=200, query=None, binary=False):
        headers = {"Accept": "application/json"}
        if auth:
            headers["Authorization"] = f"Bearer {auth}"
        if key:
            headers["x-api-key"] = key
        if body is not None:
            headers["Content-Type"] = "application/json"
        route = self.origin + "/api/" + path
        if query:
            route += "?" + urlencode(query)
        request = Request(route, method=method, headers=headers,
                          data=json.dumps(body).encode() if body is not None else None)
        try:
            response = OPEN(request, timeout=10)
        except HTTPError as error:
            response = error
        with response:
            if response.code not in ((status,) if isinstance(status, int) else status):
                raise AssertionError(f"{request.get_method()} /api/{path}: HTTP {response.code}, expected {status}")
            data = response.read()
            if binary:
                return response.code, data
            if data and response.headers.get_content_type() == "application/json":
                return json.loads(data)
            return data.decode()

    def wait(self):
        until = monotonic() + 90
        while monotonic() < until:
            try:
                self.call("Account", status=401)
                return
            except (URLError, ConnectionError, TimeoutError):
                sleep(0.5)
        raise RuntimeError("Stock Kavita did not start within 90 seconds")


def library(api, auth, name):
    return api.call("Library/create", auth=auth, body={
        "id": 0, "name": name, "type": 2, "folders": [f"/books/{name}"],
        "folderWatching": False, "includeInDashboard": True, "includeInSearch": True,
        "manageCollections": False, "manageReadingLists": False, "allowScrobbling": False,
        "allowMetadataMatching": False, "enableMetadata": True, "removePrefixForSortName": False,
        "inheritWebLinksFromFirstChapter": False, "fileGroupTypes": [2], "excludePatterns": [],
        "metadataProvider": 2,
    })["id"]


def create_reader(api, admin, name, libraries, can_download):
    email = f"{name}@wordperch.test"
    roles = ["Login", "Download"] if can_download else ["Login"]
    invitation = api.call("Account/invite", auth=admin, body={
        "email": email, "libraries": libraries, "roles": roles,
        "ageRestriction": {"ageRating": -1, "includeUnknowns": True},
    })
    # Use the stock confirmation mechanism. Extract only the token from the generated link.
    token = parse_qs(urlsplit(invitation["emailLink"]).query)["token"][0]
    response = api.call("Account/confirm-email", body={
        "email": email, "token": token, "username": name, "password": "Wp!Password-9-" + token_urlsafe(24),
    })
    key = api.call("Account/create-auth-key", auth=response["token"], body={"name": "WordPerch integration", "keyLength": 32})["key"]
    return response["id"], key


def series(api, *, key=None, auth=None, page=1, size=100):
    return api.call("Series/v2", key=key, auth=auth, query={"PageNumber": page, "PageSize": size},
                    body={"statements": [], "entityType": 0})


def wait_for_catalog(api, auth, libraries):
    until = monotonic() + 90
    while monotonic() < until:
        rows = series(api, auth=auth)
        if {row["libraryId"] for row in rows} == set(libraries):
            return rows
        sleep(0.5)
    raise RuntimeError("Stock Kavita did not scan all fixture libraries within 90 seconds")


def acquire(api, rows, key):
    items = []
    for row in rows:
        volumes = api.call("Series/volumes", key=key, query={"seriesId": row["id"]})
        for volume in volumes:
            for chapter in volume["chapters"]:
                item = {"chapterId": chapter["id"], "volumeId": volume["id"],
                        "seriesId": row["id"], "libraryId": row["libraryId"]}
                _, data = api.call("Download/chapter", key=key, query={"chapterId": chapter["id"]}, binary=True)
                items.append((item, sha256(data).hexdigest()))
    return items


def exercise(api, directory):
    api.wait()
    admin = api.call("Account/register", body={
        "username": "fixtureadmin", "email": "admin@wordperch.test", "password": "Wp!Admin-9-" + token_urlsafe(24),
    })["token"]
    library_specs = json.loads((FIXTURES / "library.json").read_text())
    libraries = {}
    for entry in library_specs["libraries"]:
        name = entry["name"]
        libraries[name] = library(api, admin, name)
        wait_for_catalog(api, admin, libraries.values())
    alice, alice_key = create_reader(api, admin, "alice", [libraries["Shared"], libraries["Alice Private"]], True)
    bob, bob_key = create_reader(api, admin, "bob", [libraries["Shared"], libraries["Bob Private"]], True)
    viewer, viewer_key = create_reader(api, admin, "viewer", [libraries["Shared"]], False)
    assert len({alice, bob, viewer}) == 3
    labels = {value: name for name, value in libraries.items()}
    accounts = [("alice", alice, alice_key, {"Shared", "Alice Private"}),
                ("bob", bob, bob_key, {"Shared", "Bob Private"}),
                ("viewer", viewer, viewer_key, {"Shared"})]
    by_name = {}
    for name, user_id, key, allowed in accounts:
        account = api.call("Account", key=key)
        assert account["id"] == user_id
        assert account["kavitaVersion"].lstrip("v") == PIN["serverVersion"]
        grant = api.call("Library/libraries", key=key)
        assert {entry["name"] for entry in grant} == allowed
        rows = series(api, key=key)
        assert {labels[row["libraryId"]] for row in rows} == allowed, name
        if len(rows) > 1:
            assert series(api, key=key, size=1)[0]["id"] != series(api, key=key, page=2, size=1)[0]["id"]
        by_name[name] = rows
    api.call("Account", key="invalid-" + token_urlsafe(24), status=401)

    expected = json.loads((directory / "sha256.json").read_text())
    original = expected["library/Shared/Harbor/Harbor.epub"]
    collision = expected["library/Alice Private/Harbor Other/Harbor Other.epub"]
    crossing = expected["library/Bob Private/Night Crossing/Night Crossing.epub"]
    alice_items = acquire(api, by_name["alice"], alice_key)
    bob_items = acquire(api, by_name["bob"], bob_key)
    assert {digest for _, digest in alice_items} == {original, collision}
    assert {digest for _, digest in bob_items} == {original, crossing}
    shared = next(item for item, digest in alice_items if digest == original)
    private = next(item for item, digest in alice_items if digest == collision)
    assert shared in [item for item, digest in bob_items if digest == original]

    for key, item in ((viewer_key, shared), (bob_key, private)):
        api.call("Download/chapter", key=key, query={"chapterId": item["chapterId"]}, status=(401, 403, 404), binary=True)
    assert api.call("Image/chapter-cover", key=bob_key, query={"chapterId": private["chapterId"]},
                    status=(401, 403, 404), binary=True)[0] in (401, 403, 404)

    progress_query = {"chapterId": shared["chapterId"]}
    progress = api.call("Reader/get-progress", key=alice_key, query=progress_query)
    assert progress["pageNum"] == 0
    markers = []
    for page in (1, 2, 1):
        api.call("Reader/progress", key=alice_key, body={**shared, "pageNum": page})
        markers.append(api.call("Reader/get-progress", key=alice_key, query=progress_query)["pageNum"])
    assert markers == [1, 2, 1]
    assert api.call("Reader/get-progress", key=bob_key, query=progress_query)["pageNum"] == 0
    return {
        "kavita": PIN["serverVersion"], "sourceRevision": PIN["sourceRevision"],
        "image": IMAGE, "scopedAccounts": [item[0] for item in accounts],
        "separateIdentityAndLibraryGrants": True, "invalidKeyRejected": True,
        "acquisitionDigests": {"alice": sorted(set(d for _, d in alice_items)), "bob": sorted(set(d for _, d in bob_items))},
        "viewerDownloadDenied": True, "bobPrivateDownloadAndCoverDenied": True,
        "rawProgressReadback": markers, "bobProgressAfterAliceWrites": 0,
    }


def run():
    with TemporaryDirectory(prefix="wordperch-kavita-contract-") as directory:
        data = Path(directory) / "fixture"
        subprocess.run(["python3", str(FIXTURES / "generate.py"), str(data)], check=True)
        label = "org.wordperch.fixture=" + token_urlsafe(12)
        container = docker("run", "--rm", "-d", "--label", label, "-p", "127.0.0.1::5000",
                           "--mount", f"type=bind,source={data / 'library'},target=/books,readonly",
                           "--tmpfs", "/kavita/config:rw", "-e", "TZ=UTC", IMAGE)
        try:
            port = docker("port", container, "5000/tcp").removeprefix("127.0.0.1:")
            if not port.isdecimal():
                raise RuntimeError("The fixture port must be published on loopback")
            result = exercise(Kavita(port), data)
            result["platform"] = docker("image", "inspect", IMAGE, "--format", "{{.Os}}/{{.Architecture}}")
            print(json.dumps(result, indent=2))
        finally:
            docker("stop", "-t", "5", container)


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.parse_args()
    run()
