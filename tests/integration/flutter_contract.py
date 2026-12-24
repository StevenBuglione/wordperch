"""Exercise the Dart repositories against the packaged server on loopback."""
from contextlib import contextmanager
from pathlib import Path
import os
import subprocess
import tempfile
import signal

from kavita_contract import PASSPHRASE
from intelligence_demo import STORY, fixture_server, sample_publication, stop, synthetic_reading, wait_for_server


@contextmanager
def reading_server(*, publication=None, owner=False, separate_libraries=False,
                   markdown=False, setup_data=None, web_root=None, catalog=False, series=1, settings=None):
    with fixture_server(compare=True) as (tmp, books, server, _, env, wp):
        if web_root is not None:
            # Preserve the current/web link across a staged reader switch.
            env["WORDPERCH_WEB_DIR"] = str(web_root.absolute())
        env.update(settings or {})
        books.separate_libraries = separate_libraries
        books.catalog = catalog
        books.series = series
        books.epub = publication.read_bytes() if publication else sample_publication(
            ["The lantern by the quay glowed steadily. " * 260, STORY, "Jory watched Mara leave. Mara called to Jory. A last ferry crossed."]
        )

        def admin(task):
            return subprocess.check_output([server, "admin", task], env=env, stderr=subprocess.DEVNULL, text=True).strip()

        dictionary = tmp / "dictionary.tsv"
        dictionary.write_text("lantern\tnoun\tA lamp in a protective case.\n", encoding="utf-8")
        env["WORDPERCH_DICTIONARY"] = str(dictionary)
        if markdown:
            wp.markdown = tmp / "markdown"
            env["WORDPERCH_AUTOMATION_EXPORT_DIR"] = str(wp.markdown)
        admin("init-key")
        claim = admin("claim")
        process = subprocess.Popen([server], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            @contextmanager
            def interrupt():
                # Freeze only this synthetic process, including established keep-alive
                # connections. Removing adb reverse would leave open sockets usable.
                process.send_signal(signal.SIGSTOP)
                try:
                    yield
                finally:
                    process.send_signal(signal.SIGCONT)

            wp.interrupt = interrupt
            wait_for_server(wp, process)
            _, owner_session = wp.request("setup/claim", body=dict(code=claim, name="Synthetic"), status=201)
            _, reader = wp.join("reader")
            book = synthetic_reading(tmp / "db", in_context=True, prepare_only=publication is not None,
                                     open_book=lambda b: wp.request(f"books/{b}/prepare", method="POST", session=reader)[0])
            if setup_data is not None:
                setup_data(tmp / "db" / "wordperch.sqlite3", book)
            # For tools that drive the prepared server from outside (tests/integration/serve.py).
            wp.state, wp.env, wp.server, wp.process = tmp, env, server, process
            wp.owner_session, wp.reader_session, wp.library = owner_session, reader, books
            yield (wp, book, owner_session) if owner else (wp, book)
        finally:
            stop(process)


def run():
    root = Path(__file__).resolve().parents[2]
    with tempfile.TemporaryDirectory() as tmp:
        # Record every JSON reply, then decode each with the generated client's strict models.
        log = Path(tmp) / "wire.ndjson"
        env = {**os.environ, "WORDPERCH_WIRE_LOG": str(log)}
        with reading_server() as (wp, book):
            # Flutter's own test runner: the reader's data code uses Flutter, which plain Dart can't load.
            subprocess.run(["flutter", "test", "--no-pub", "tool/contract_probe.dart"], cwd=root / "apps/flutter", check=True,
                           timeout=240, env={**env, "WORDPERCH_PROBE_SERVER": wp.origin, "WORDPERCH_PROBE_BOOK": book,
                                         "WORDPERCH_PROBE_PASSWORD": PASSPHRASE})
        subprocess.run(["dart", "run", "tool/wire_check.dart", str(log)], cwd=root / "apps/flutter", check=True,
                       timeout=120)


if __name__ == "__main__":
    run()
