import hashlib
import io
import json
import os
from pathlib import Path
import socket
import subprocess
import tempfile
import threading
import time
import urllib.error
import urllib.request
import urllib.parse
import uuid
import zipfile
from base64 import b64decode
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

# Use valid images of different editions to exercise both the EPUB and OPDS paths.
from widget_art import progress_ring, EMPTY_COVER, cover_payload
embedded_image = b64decode(progress_ring(28))
catalog_image = b64decode(progress_ring(74))
atom = 'http://www.w3.org/2005/Atom'
bytes_file = io.BytesIO()
with zipfile.ZipFile(bytes_file, 'w') as archive:
    archive.writestr('mimetype', 'application/epub+zip')
    archive.writestr('META-INF/container.xml', '<container><rootfiles><rootfile full-path="book.opf"/></rootfiles></container>')
    archive.writestr('book.opf', '<package><manifest><item id="one" href="first.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="one"/></spine></package>')
    archive.writestr('first.xhtml', '<body><p>One two three four.</p></body>')
data = bytes_file.getvalue()
with zipfile.ZipFile(io.BytesIO(data)) as template:
    second_file = io.BytesIO()
    with zipfile.ZipFile(second_file,'w') as second:
        for item in template.namelist():
            original = template.read(item)
            if item == 'book.opf':
                original = original.replace(b'<manifest>', b'<manifest><item id="jacket" href="jacket.png" properties="cover-image" media-type="image/png"/>')
            second.writestr(item,original)
        second.writestr('jacket.png',embedded_image)
second_edition = hashlib.sha256(second_file.getvalue()).hexdigest()
writes = []

class Kavita(BaseHTTPRequestHandler):
    def log_message(self, *_): pass
    def do_GET(self):
        if self.path == '/feed':
            return self.result(f'<feed xmlns="{atom}"><entry><category label="Travel"/><link rel="subsection" type="application/atom+xml" href="/series/99"/></entry></feed>'.encode())
        if self.path == '/series/99':
            entries = ''.join(f'<entry><link rel="http://opds-spec.org/image/thumbnail" href="/covers/{book_id}.png"/><title>{title}</title><author><name>J. Coast</name></author><author><name>T. Reed</name></author><category term="History"/><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="/chapter/{book_id}/download"/></entry>'
                              for book_id, title in [(21, 'Book'), (22, 'Second Book')])
            return self.result(f'<feed xmlns="{atom}">{entries}</feed>'.encode())
        if self.path in ('/chapter/21/download', '/chapter/22/download'):
            return self.result(data if self.path.startswith('/chapter/21/') else second_file.getvalue())
        if self.path in ('/covers/21.png','/covers/22.png'):
            return self.result(catalog_image, 'image/png')
        if self.path.startswith('/kosync/syncs/progress/'):
            return self.result(json.dumps({'progress':'#_doc_fragment_1','device':'Kindle','timestamp':1740000000}).encode(), 'application/json')
        self.send_error(404)
    def do_PUT(self):
        assert self.path == '/kosync/syncs/progress'
        assert self.headers['x-auth-user'] == 'unit'
        writes.append(json.loads(self.rfile.read(int(self.headers['Content-Length']))))
        self.result(b'{}', 'application/json')
    def result(self, payload, media='application/atom+xml'):
        self.send_response(200)
        self.send_header('Content-Type',media)
        self.end_headers()
        self.wfile.write(payload)

mock = ThreadingHTTPServer(('127.0.0.1',0),Kavita)
threading.Thread(target=mock.serve_forever, daemon=True).start()
mock_url = f'http://127.0.0.1:{mock.server_port}'
with socket.socket() as port:
    port.bind(('127.0.0.1',0))
    gateway_port = port.getsockname()[1]
base = f'http://127.0.0.1:{gateway_port}'
def request(path, payload=None, login='owner@example.test', headers=None, method=None, mount='/wordperch'):
    values = json.dumps(payload).encode() if payload else None
    supplied = {'Content-Type': 'application/json', **(headers or {})}
    if login is not None:
        supplied['Tailscale-User-Login'] = login
    return urllib.request.urlopen(urllib.request.Request(base+mount+path, data=values,
           headers=supplied, method=method), timeout=10)

def rejected(status, path, **options):
    try:
        with request(path, **options):
            raise AssertionError(f'Expected {status} for {path}')
    except urllib.error.HTTPError as error:
        assert error.code == status
        assert error.headers.get('Access-Control-Allow-Origin') is None

with tempfile.TemporaryDirectory() as tmp:
    env = {**os.environ, 'FLOWREAD_PORT':str(gateway_port), 'FLOWREAD_DB':tmp+'/test.sqlite', 'FLOWREAD_OPDS':mock_url+'/feed',
           'FLOWREAD_TAILSCALE_LOGIN':'owner@example.test','FLOWREAD_GATEWAY_TOKEN':'',
           'WORDPERCH_TV_EDITIONS':tmp+'/tv-editions', 'FLOWREAD_KOSYNC_URL':mock_url+'/kosync',
           'FLOWREAD_KOSYNC_USER':'unit','FLOWREAD_KOSYNC_KEY':'mock'}
    server = subprocess.Popen(['python','server/flowread.py'],env=env)
    try:
        for attempt in range(20):
            try:
                with request('/health'): break
            except OSError: time.sleep(.05)
        with request('/library', mount='/flowread') as response:
            entry = json.load(response)[0]
            assert entry['id'] == '21' and entry['authors'] == ['J. Coast', 'T. Reed'] and entry['genres'] == ['Travel', 'History']
        with request('/health', mount='') as response:
            assert json.load(response) == {'ok': True}
        rejected(404, '/library', mount='/wordperch-old')
        rejected(403, '/library', login=None, headers={'Authorization': 'Bearer legacy'})
        rejected(403, '/library', login='shared@example.test')
        rejected(403, '/widget', login=None)
        rejected(403, '/widget', login='shared@example.test')
        rejected(403, '/resume', login=None)
        rejected(403, '/resume', login='shared@example.test')
        rejected(403, '/library', headers={'Origin': 'https://untrusted.example'})
        rejected(403, '/session', payload={'id': '21'}, headers={'Origin': 'null'})
        rejected(403, '/library', headers={'Sec-Fetch-Site': 'cross-site'})
        rejected(403, '/assistant/history', login=None)
        rejected(403, '/assistant/history', login='shared@example.test')
        rejected(403, '/diagnostics', login=None)
        event = {'id':str(uuid.uuid4()),'run':str(uuid.uuid4()),'at':int(time.time() * 1000),'version':'v0.2.14',
                 'event':'assistant.transcribed','data':{'source':'gateway','length':45,'transcript':'private sample'}}
        with request('/diagnostics',{'events':[event,event]}) as response:
            assert response.status == 204
        with request('/diagnostics?' + urllib.parse.urlencode({'run':event['run']})) as response:
            events = json.load(response)['events']
            assert len(events) == 1 and events[0]['version'] == 'v0.2.14'
            assert events[0]['data'] == {'source':'gateway','length':45}
        first_turn = {'id':str(uuid.uuid4()),'created':100,'question':'What is the harbor name?',
                      'reply':'São Bento.','title':'The Lighthouse','chapter':'First chapter'}
        second_turn = {'id':str(uuid.uuid4()),'created':200,'question':'Show my library.',
                       'reply':'Opened your library.','title':'Library','chapter':''}
        with request('/assistant/history',first_turn) as response:
            assert response.status == 204
        with request('/assistant/history',second_turn) as response:
            assert response.status == 204
        with request('/assistant/history',{**first_turn,'reply':'Duplicate request'}) as response:
            assert response.status == 204
        with request('/assistant/history?limit=1') as response:
            history = json.load(response)
            assert history['entries'] == [second_turn]
        with request('/assistant/history?' + urllib.parse.urlencode({'limit':1,'before':history['cursor']})) as response:
            assert json.load(response) == {'entries':[first_turn],'cursor':None}
        with request('/assistant/history?' + urllib.parse.urlencode({'q':'SÃO'})) as response:
            assert json.load(response)['entries'] == [first_turn]
        origin = {'Origin': 'capacitor://localhost'}
        with request('/library', login=None, headers=origin, method='OPTIONS') as response:
            assert response.status == 204
            assert response.headers['Access-Control-Allow-Origin'] == origin['Origin']
        with request('/library', headers=origin) as response:
            assert response.headers['Access-Control-Allow-Origin'] == origin['Origin']
            assert json.load(response)[0]['id'] == '21'
        with request('/widget') as response:
            widget = json.load(response)
            assert widget['title'] == 'Open a book to begin'
            assert widget['cover'] == EMPTY_COVER
            empty_ring = b64decode(widget['ring'], validate=True)
            assert empty_ring.startswith(b'\x89PNG\r\n\x1a\n')
            assert empty_ring[16:24] == b'\x00\x00\x00\x64' * 2
        with request('/resume') as response:
            assert response.status == 204
        with request('/books/21') as response:
            edition = response.headers['X-FlowRead-Edition']
            assert edition == hashlib.sha256(data).hexdigest()
        pack = Path(env["WORDPERCH_TV_EDITIONS"], "21", edition)
        pack.mkdir(parents=True)
        (pack / "index.json").write_text(json.dumps({
            "edition": edition, "title": "At sea", "count": 4,
            "sections": [{"start": 0, "end": 4, "image": "portrait", "blocks": [{"start": 0}, {"start": 2}]}],
            "people": [{"name": "Reader", "image": "portrait"}],
            "hero": "portrait", "art": {"portrait": 3, "chapter": 0},
        }))
        (pack / "0.json").write_text("[]")
        (pack / "2.json").write_text("[2]")
        (pack / "portrait.webp").write_bytes(b"test portrait")
        (pack / "chapter.webp").write_bytes(b"test chapter")
        route = "/tv/editions/21"
        rejected(403, route, login=None)
        rejected(404, "/tv/editions/22")
        with request(route) as response:
            tv = json.load(response)
            assert not tv["hero"] and not tv["people"] and not tv["sections"][0]["image"]
        rejected(404, route + "/" + edition + "/art/portrait")
        rejected(404, route + "/" + "e" * 64 + "/art/chapter")
        rejected(404, route + "/" + edition + "/chapter/77")
        with request(route + "/" + edition + "/art/chapter") as response:
            assert response.headers["Content-Type"] == "image/webp" and response.read() == b"test chapter"
        with request(route + "/" + edition + "/chapter/0") as response:
            assert json.load(response) == []
        with request(route + "/" + edition + "/chapter/2") as response:
            assert json.load(response) == [2]
        with request('/books/21?format=reader', headers={**origin,'Range':'bytes=0-63'}) as response:
            assert response.status == 206 and response.headers['X-FlowRead-Edition'] == edition
            assert 'Content-Range' in response.headers['Access-Control-Expose-Headers']
            digest = response.headers['X-Wordperch-Digest']
            first = response.read()
            assert len(first) == 64
        with request('/books/21?format=reader',headers={'Range':'bytes=64-999999'}) as response:
            compact = first + response.read()
            assert hashlib.sha256(compact).hexdigest() == digest
            with zipfile.ZipFile(io.BytesIO(compact)) as epub:
                assert epub.read('META-INF/container.xml') == zipfile.ZipFile(io.BytesIO(data)).read('META-INF/container.xml')
        locator={'edition':edition,'index':2,'spine':1,'fraction':.5,'wpm':330,'savedAt':2}
        for invalid_wpm in (99, float('nan'), float('inf')):
            rejected(400, '/progress/21', payload={**locator, 'wpm':invalid_wpm})
        with request('/progress/21',locator) as response:
            assert json.load(response)['kavitaSynced']
        assert writes[0]['progress'] == '#_doc_fragment_1'
        with request('/progress/21') as response:
            saved=json.load(response)
            assert saved['exact']['index']==2 and saved['kavita']['device']=='Kindle'
        with request('/widget') as response:
            widget = json.load(response)
            assert (widget['title'], widget['chapter'], widget['progressCaption'], widget['recent']) == ('Book', '', '50% read', '')
            assert b64decode(widget['ring'], validate=True) != empty_ring
            assert b64decode(widget['cover']) == cover_payload(catalog_image)
        with request('/books/22') as response:
            assert response.headers['X-FlowRead-Edition'] == second_edition
        with request('/progress/22', {**locator,'edition':second_edition, 'wpm':1200, 'title': 'Second Book', 'chapter': 'Chapter 2\nThe River', 'savedAt': 3}): pass
        with request('/resume') as response:
            position = json.load(response)
            assert (position['id'], position['edition'], position['index'], position['wpm']) == ('22', second_edition, 2, 1200)
        with request('/widget') as response:
            widget = json.load(response)
            assert b64decode(widget['cover']) == cover_payload(embedded_image)
            assert (widget['title'], widget['chapter'], widget['progress'], widget['recent']) == (
                'Second Book', 'Chapter 2 The River', '50% of book', 'Recently read\nBook')
        # Opening the previous book wins immediately even before advancing one word.
        opened={**locator,'id':'21','title':'Book','chapter':'Opening','complete':False,'openedAt':10,'savedAt':10,'index':3,'textOffset':15,'spine':1,'wpm':250}
        with request('/widget/reading',opened):pass
        with request('/widget/reading',{**opened,'id':'22','edition':second_edition,'title':'Second Book','openedAt':20,'savedAt':20}):pass
        with request('/widget/reading',{**opened,'savedAt':100}):pass
        with request('/widget') as response:
            widget=json.load(response)
            assert widget['title']=='Second Book' and b64decode(widget['cover'])==cover_payload(embedded_image)
            assert response.headers['Cache-Control']=='no-store'
        with request('/widget/reading',{**opened,'openedAt':110,'savedAt':110}):pass
        with request('/widget/reading',{**opened,'chapter':'Delayed offline save','openedAt':10,'savedAt':120}):pass
        with request('/widget') as response:
            widget=json.load(response)
            assert (widget['title'],widget['chapter'])==('Book','Opening')
            assert b64decode(widget['cover'])==cover_payload(catalog_image)
        with request('/resume') as response:
            resume=json.load(response)
            assert (resume['id'],resume['chapter'],resume['index'])==('21','Opening',3)
        local={**opened,'id':'local:'+'a'*64,'edition':'a'*64,'title':'Imported book','openedAt':130,'savedAt':130}
        with request('/widget/reading',local):pass
        with request('/widget') as response:
            widget=json.load(response)
            assert widget['title']=='Imported book' and widget['cover']==EMPTY_COVER
        try:
            request('/progress/21',{**locator,'index':1,'savedAt':1})
        except urllib.error.HTTPError as error:
            assert error.code==409
        else:
            raise AssertionError('A stale checkpoint overwrote the new one')
        with request('/session',{'id':'21','edition':edition,'index':2,'wpm':1200,'active':True,'playing':True}): pass
        with request('/session?after=0') as response:
            frame = json.load(response)
            assert (frame['index'], frame['wpm']) == (2, 1200)
        print('Passed: authenticated OPDS and EPUB retrieval, KOSync PUT, exact checkpoint, stale checkpoint rejection, live mirror relay, private dashboard data.')
    finally:
        server.terminate()
        server.wait(timeout=5)
    key = 'wordperch-test-access-key'
    auth_env = {**env, 'FLOWREAD_TAILSCALE_LOGIN':'', 'FLOWREAD_GATEWAY_TOKEN':key}
    server = subprocess.Popen(['python','server/flowread.py'], env=auth_env)
    try:
        for attempt in range(20):
            try:
                with request('/health'): break
            except OSError: time.sleep(.05)
        rejected(401, '/library')
        rejected(401, '/library', login=None, headers={'Authorization':'Bearer incorrect'})
        auth = {'Authorization':'Bearer ' + key}
        rejected(403, '/library', login=None, headers={**auth, 'Origin':'https://untrusted.example'})
        with request('/library', login=None, headers={**origin, **auth}) as response:
            assert response.status == 200
            assert response.headers['Access-Control-Allow-Origin'] == 'capacitor://localhost'
            assert json.load(response)[0]['id'] == '21'
        with request('/progress/21', login=None, headers=auth) as response:
            assert json.load(response)['exact']['index'] == 2
        current = {"edition": edition, "spine": 1, "index": 2, "textOffset": 3,
                   "fraction": 0.5, "wpm": 300, "savedAt": int(time.time()*1000), "chapter":"Opening"}
        with request("/progress/21", current, login=None, headers=auth):
            pass
        with request(route, login=None, headers=auth) as response:
            tv = json.load(response)
            assert tv["position"]["textOffset"] == 3 and tv["people"][0]["name"] == "Reader" and tv["hero"] == "portrait"
        with request(route + "/" + edition + "/art/portrait", login=None, headers=auth) as response:
            assert response.read() == b"test portrait"

        print('Passed: optional gateway access key, missing/wrong key rejection, CORS and saved positions.')
    finally:
        server.terminate()
        server.wait(timeout=5)
        mock.shutdown()
