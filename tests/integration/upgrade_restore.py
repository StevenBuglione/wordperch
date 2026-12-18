"""Exercise an installed SQLite migration and isolated rollback using two supplied images.

    python3 tests/integration/upgrade_restore.py <previous-image> <candidate-image>
    python3 tests/integration/upgrade_restore.py --build

--build makes both with tests/integration/server_image.py and removes them afterwards (#270, M10 slice S7): the
previous image is the Kotlin server alone, built from the commit before the newest migration (which must be no newer
than the archived Kotlin server, kotlin_server_archive.py), and the candidate is this checkout's server
WORDPERCH_TEST_SERVER names (Rust by default), which must migrate the older database itself.
"""
import json
from pathlib import Path
import socket
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import monotonic, sleep
from uuid import uuid4

from kavita_contract import WordPerch


def main(old, new):
    if old == new:
        raise ValueError('Supply distinct local image tags.')
    label = 'wordperch-upgrade-' + uuid4().hex[:12]
    images = {'before': old, 'after': new}
    for image in images.values():
        docker('image', 'inspect', image)
    with TemporaryDirectory(prefix=label) as folder:
        root = Path(folder)
        names = {name: f'{label}-{name}' for name in ('state', 'restored', 'assets', 'snapshots')}
        for volume in names.values():
            docker('volume', 'create', volume)
        with socket.socket() as reserved:
            reserved.bind(('127.0.0.1', 0))
            port = reserved.getsockname()[1]
        state = names['state']
        container = label
        wp = WordPerch(port)

        def stop():
            if subprocess.run(['docker', 'container', 'inspect', container], stdout=subprocess.DEVNULL,
                              stderr=subprocess.DEVNULL).returncode == 0:
                docker('container', 'rm', '-f', container)

        def start(image, volume):
            docker('run', '--pull', 'never', '-d', '--name', container, '-p', f'127.0.0.1:{port}:8785',
                   '-e', f'WORDPERCH_LOCAL_PORT={port}', '-v', f'{volume}:/var/lib/wordperch/state',
                   '-e', 'WORDPERCH_BASE_PATH=/private',
                   '-v', f"{names['assets']}:/var/lib/wordperch/assets", '-v', f"{names['snapshots']}:/var/lib/wordperch/snapshots",
                   image)
            deadline = monotonic() + 20
            while monotonic() < deadline:
                try:
                    wp.request('setup/status', timeout=1)
                    return
                except OSError:
                    sleep(.25)
            raise RuntimeError('The fixture server did not become ready.')

        def live(*args):
            return docker('exec', container, 'wordperch', *args).splitlines()[-1]

        def claims(recover=False):
            code = live('admin', 'recover' if recover else 'claim')
            return wp.request('setup/claim', body={'code': code, 'name': 'Fixture Owner'}, status=201)[1]

        def snapshot(name):
            return json.loads(live('backup', 'create', '/var/lib/wordperch/snapshots/' + name))

        try:
            start(old, state)
            # Use the service UID for snapshots, with a separate disposable mounted volume.
            docker('exec', '--user', '0', container, 'chown', '10001:10001', '/var/lib/wordperch/snapshots')
            owner = claims()
            before = snapshot('before')
            stop()
            start(new, state)
            assert wp.request('me', session=owner)[0]['name'] == 'Fixture Owner'
            renewed = claims(recover=True)
            wp.request('me', session=owner, status=401)
            assert wp.request('me', session=renewed)[0]['name'] == 'Fixture Owner'
            after = snapshot('after')
            assert after['schema'] > before['schema']
            # Retain the newer snapshot and intact live volume. Restore into a new volume for rollback.
            stop()
            docker('run', '--pull', 'never', '--rm', '--user', '0',
                   '-v', f"{names['restored']}:/var/lib/wordperch/state",
                   '-v', f"{names['snapshots']}:/var/lib/wordperch/snapshots:ro", new,
                   'sh', '-eu', '-c',
                   'wordperch backup restore /var/lib/wordperch/snapshots/before /var/lib/wordperch/state/rollback && '
                   'mv /var/lib/wordperch/state/rollback/wordperch.sqlite3 /var/lib/wordperch/state/ && '
                   'chown 10001:10001 /var/lib/wordperch/state/wordperch.sqlite3')
            start(old, names['restored'])
            wp.request('me', session=renewed, status=401)
            rolled_back_owner = claims(recover=True)
            assert wp.request('me', session=rolled_back_owner)[0]['name'] == 'Fixture Owner'
            assert snapshot('rollback')['schema'] == before['schema']
            stop()
            start(new, state)
            assert wp.request('me', session=renewed)[0]['name'] == 'Fixture Owner'
            print(json.dumps({'beforeSchema': before['schema'], 'afterSchema': after['schema'],
                              'previousSnapshot': before['sha256'], 'keptNewerSnapshot': after['sha256']}))
        finally:
            stop()
            for volume in names.values():
                docker('volume', 'rm', volume)


def docker(*args):
    return subprocess.check_output(['docker', *args], text=True, timeout=90).strip()


def built():
    """Builds the previous and candidate images, runs the check on them and removes them."""
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import server_image  # noqa: E402
    import kotlin_server_archive  # noqa: E402
    root = server_image.ROOT
    script = max((root / 'crates/wordperch-store/migrations').glob('V*.sql'),
                 key=lambda p: int(p.name[1:].split('_')[0]))
    # The commit that added the newest migration, followed across the move out of services/server (M10 S9).
    newest = subprocess.check_output(['git', 'log', '--follow', '--diff-filter=A', '--format=%H', '--', script],
                                     cwd=root, text=True).split()[-1]
    if subprocess.run(['git', 'merge-base', '--is-ancestor', newest, kotlin_server_archive.KOTLIN_SERVER],
                      cwd=root).returncode:
        sys.exit(f'{script.name} is newer than the archived Kotlin server: the previous image must be a Rust one.')
    images = []
    try:
        images.append(server_image.build('kotlin', revision=newest + '^'))
        images.append(server_image.build())
        main(*images)
    finally:
        for image in images:
            docker('image', 'rm', image)


if __name__ == '__main__':
    if sys.argv[1:] == ['--build']:
        built()
    elif len(sys.argv) != 3:
        raise SystemExit('Usage: upgrade_restore.py <previous-image> <candidate-image> | --build')
    else:
        main(*sys.argv[1:])
