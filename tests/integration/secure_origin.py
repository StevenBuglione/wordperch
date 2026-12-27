"""A made-up library behind HTTPS and the base path /private, on this computer only. Needs OpenSSL (OPENSSL_BIN).

[SecureDoor] can shut, as when the connection to the server goes, without stopping the server.
"""
from contextlib import contextmanager, suppress
import socket
import ssl
import subprocess
from threading import Thread
from urllib.request import HTTPSHandler, ProxyHandler, build_opener

import kavita_contract
from intelligence_demo import fixture_server, sample_publication, stop, wait_for_server
from tv_study import CHAPTER, seed

BASE = "/private"


class SecureDoor:
    """Takes HTTPS and hands the bytes on to the server's own port."""

    def __init__(self, tls, behind):
        self.tls, self.behind, self.open, self.live = tls, behind, True, set()
        self.listener = socket.create_server(("127.0.0.1", 0))
        self.origin = f"https://localhost:{self.listener.getsockname()[1]}"
        Thread(target=self._welcome, daemon=True).start()

    def _welcome(self):
        with suppress(OSError):
            while True:
                visitor, _ = self.listener.accept()
                if self.open:
                    Thread(target=self._serve, args=(visitor,), daemon=True).start()
                else:
                    visitor.close()

    def _serve(self, visitor):
        try:
            visitor.settimeout(20)
            outside = self.tls.wrap_socket(visitor, server_side=True)
            outside.settimeout(None)
            inside = socket.create_connection(("127.0.0.1", self.behind))
        except OSError:
            visitor.close()
            return
        self.live |= {outside, inside}
        back = Thread(target=self._carry, args=(inside, outside), daemon=True)
        back.start()
        self._carry(outside, inside)
        back.join(5)
        for end in (outside, inside):
            self.live.discard(end)
            end.close()

    @staticmethod
    def _carry(source, target):
        with suppress(OSError):
            while data := source.recv(65536):
                target.sendall(data)
        for end in (source, target):
            with suppress(OSError):
                end.shutdown(socket.SHUT_RDWR)

    def shut(self):
        self.open = False
        for end in list(self.live):
            with suppress(OSError):
                end.shutdown(socket.SHUT_RDWR)

    def unlock(self):
        self.open = True


@contextmanager
def secure_study(more=()):
    """Yields the client, the book, its reader's session and the door. The book has a saved explanation, a saved
    recap and one card that is due. A second person, robin, has an account of their own.
    `more` adds paragraphs to the end of the book."""
    with fixture_server(compare=True) as (tmp, books, server, _, env, wp):
        books.epub = sample_publication((*CHAPTER, *more))
        books.inferences = []
        authority, tls = kavita_contract.create_private_ca(tmp)
        door = SecureDoor(tls, int(env["WORDPERCH_PORT"]))
        env.update(WORDPERCH_BASE_PATH=BASE, WORDPERCH_PUBLIC_ORIGIN=door.origin)
        wp.origin = door.origin + BASE
        usual, trusted = kavita_contract.OPEN, ssl.create_default_context(cafile=str(authority))
        kavita_contract.OPEN = build_opener(
            ProxyHandler({}), kavita_contract.NoRedirects(), HTTPSHandler(context=trusted)).open

        def admin(task):
            return subprocess.check_output([server, "admin", task], env=env, stderr=subprocess.DEVNULL, text=True).strip()

        admin("init-key")
        claim = admin("claim")
        process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            wait_for_server(wp, process)
            wp.request("setup/claim", body=dict(code=claim, name="Synthetic"), status=201)
            _, reader = wp.join("reader")
            book, _ = seed(tmp / "db", wp, reader)
            wp.enroll("robin", wp.invite("robin"))
            wp.database, wp.asked = tmp / "db/wordperch.sqlite3", books.inferences
            yield wp, book, reader, door
        finally:
            kavita_contract.OPEN = usual
            stop(process)
            door.shut()
            door.listener.close()
