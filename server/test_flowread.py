import hashlib
import io
import json
import os
import socket
import subprocess
import tempfile
import threading
import time
import urllib.error
import urllib.request
import zipfile
from base64 import b64decode
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

atom = 'http://www.w3.org/2005/Atom'
bytes_file = io.BytesIO()
with zipfile.ZipFile(bytes_file, 'w') as archive:
    archive.writestr('mimetype', 'application/epub+zip')
    archive.writestr('META-INF/container.xml', '<container><rootfiles><rootfile full-path="book.opf"/></rootfiles></container>')
    archive.writestr('book.opf', '<package><manifest><item id="one" href="first.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="one"/></spine></package>')
    archive.writestr('first.xhtml', '<body><p>One two three four.</p></body>')
data = bytes_file.getvalue()
writes = []

class Kavita(BaseHTTPRequestHandler):
    def log_message(self, *_): pass
    def do_GET(self):
        if self.path == '/feed':
            entries = ''.join(f'<entry><title>{title}</title><link rel="http://opds-spec.org/acquisition" type="application/epub+zip" href="/chapter/{book_id}/download"/></entry>'
                              for book_id, title in [(21, 'Book'), (22, 'Second Book')])
            return self.result(f'<feed xmlns="{atom}">{entries}</feed>'.encode())
        if self.path in ('/chapter/21/download', '/chapter/22/download'):
            return self.result(data)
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
def request(path, payload=None, login='owner@example.test', headers=None, method=None):
    values = json.dumps(payload).encode() if payload else None
    supplied = {'Content-Type': 'application/json', **(headers or {})}
    if login is not None:
        supplied['Tailscale-User-Login'] = login
    return urllib.request.urlopen(urllib.request.Request(base+path, data=values,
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
           'FLOWREAD_KOSYNC_URL':mock_url+'/kosync',
           'FLOWREAD_KOSYNC_USER':'unit','FLOWREAD_KOSYNC_KEY':'mock'}
    server = subprocess.Popen(['python','server/flowread.py'],env=env)
    try:
        for attempt in range(20):
            try:
                with request('/health'): break
            except OSError: time.sleep(.05)
        rejected(403, '/library', login=None, headers={'Authorization': 'Bearer legacy'})
        rejected(403, '/library', login='shared@example.test')
        rejected(403, '/widget', login=None)
        rejected(403, '/widget', login='shared@example.test')
        rejected(403, '/resume', login=None)
        rejected(403, '/resume', login='shared@example.test')
        rejected(403, '/library', headers={'Origin': 'https://untrusted.example'})
        rejected(403, '/session', payload={'id': '21'}, headers={'Origin': 'null'})
        rejected(403, '/library', headers={'Sec-Fetch-Site': 'cross-site'})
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
            empty_ring = b64decode(widget['ring'], validate=True)
            assert empty_ring.startswith(b'\x89PNG\r\n\x1a\n')
            assert empty_ring[16:24] == b'\x00\x00\x00\x64' * 2
        with request('/resume') as response:
            assert response.status == 204
        with request('/books/21') as response:
            edition = response.headers['X-FlowRead-Edition']
            assert edition == hashlib.sha256(data).hexdigest()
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
        with request('/books/22') as response:
            assert response.headers['X-FlowRead-Edition'] == edition
        with request('/progress/22', {**locator, 'wpm':1200, 'title': 'Second Book', 'chapter': 'Chapter 2\nThe River', 'savedAt': 3}): pass
        with request('/resume') as response:
            position = json.load(response)
            assert (position['id'], position['edition'], position['index'], position['wpm']) == ('22', edition, 2, 1200)
        with request('/widget') as response:
            widget = json.load(response)
            assert (widget['title'], widget['chapter'], widget['progress'], widget['recent']) == (
                'Second Book', 'Chapter 2 The River', '50% of book', 'Recently read\nBook')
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
        print('Passed: optional gateway access key, missing/wrong key rejection, CORS and saved positions.')
    finally:
        server.terminate()
        server.wait(timeout=5)
        mock.shutdown()
