import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/offline/downloads.dart';
import 'package:wordperch_playground/data/offline/saved_books.dart';
import 'package:wordperch_playground/data/offline/saved_copy.dart';
import 'package:wordperch_playground/data/offline/storage.dart';
import 'package:wordperch_playground/domain/app_lock.dart';

import 'queue_fixture.dart';
import 'support/two_readers.dart';

const _place = {'href': 'a', 'offset': 4, 'revision': 3};

http.Response _json(Object value, [int status = 200]) => http.Response(
  jsonEncode(value),
  status,
  headers: {'content-type': 'application/json'},
);

http.Response _refusal() => _json({'code': 'book_not_found'}, 404);

class _Phone {
  _Phone(
    this.answers, {
    this.signedIn = 'bob',
    this.owner = 'bob',
    MemoryStore? store,
    ShelfFiles? files,
  }) : store = store ?? MemoryStore(),
       files = files ?? ShelfFiles();
  final Map<String, http.Response Function()> answers;
  final String signedIn, owner;
  final MemoryStore store;
  int revision = 3;
  http.Response? Function()? placeAnswer;
  Json current = _place;
  Map<String, String> get stored => {
    for (final MapEntry(:key, :value) in store.data.entries) key: ?value,
  };
  final ShelfFiles files;
  final written = <String>[];
  late final books = SavedBooks(store, files, owner);
  late final api = Api(
    Uri.parse('https://books.example'),
    client: MockClient((request) async {
      final path = request.url.path;
      if (path.endsWith('/me')) {
        return _json({
          'id': signedIn,
          'role': 'reader',
          'name': signedIn,
          'permissions': <String, bool>{},
        });
      }
      if (path.endsWith('/progress')) {
        if (placeAnswer?.call() case final refusal?) return refusal;
        if (request.method != 'GET') written.add('$path ${request.body}');
        return _json({
          ...current,
          if (current == _place)
            'revision': request.method == 'GET' ? revision : revision + 1,
        });
      }
      final answer = answers[path.split('/').last];
      return answer == null ? _json({'id': 'any'}) : answer();
    }),
  );
  late final downloads = Downloads(books, api, owner, allowed: true);

  Future<void> keep(
    String id, {
    bool waiting = false,
    Json place = _place,
    List<String> chapters = const [],
  }) async {
    await books.keep({
      'bookId': id,
      'title': 'Title of $id',
      'editionId': 'edition-$id',
      'manifest': {
        'editionId': 'edition-$id',
        'title': id,
        'chapters': <Json>[],
        'blocks': [
          for (final href in chapters) {'href': href, 'start': 0, 'end': 50},
        ],
      },
      'savedAt': 1,
      'texts': {'block': 'Text of $id'},
      'markup': {
        'a': [
          {'kind': 'figure', 'image': 'map.png'},
        ],
      },
      if (waiting) 'place': place,
      if (waiting) 'placeUnsent': true,
    });
    for (final path in [coverPath, 'map.png']) {
      await books.keepPicture(id, 'edition-$id', path, 'cGljdHVyZQ==');
    }
    expect(await seen(id), {'text', coverPath, 'map.png'});
  }

  Future<Set<String>> seen(String id) async {
    final copy = await books.open(id);
    return {
      if (copy?.text('block') != null) 'text',
      for (final path in [coverPath, 'map.png'])
        if (await copy?.picture(path) != null) path,
    };
  }

  Future<List<String>> listed() async => [
    for (final entry in await books.list()) entry.id,
  ];
}

Future<_Phone> _shared(
  http.Response Function() answer, {
  String signedIn = 'bob',
  bool waiting = false,
}) async {
  final phone = _Phone({'harbor': answer}, signedIn: signedIn);
  await phone.books.connect();
  await phone.keep('harbor', waiting: waiting);
  await phone.keep('quay');
  return phone;
}

void main() {
  test('a book written down for the wrong reader goes, with its text and '
      'pictures, and the others stay', () async {
    final phone = await _shared(_refusal);
    await phone.downloads.reached();
    expect(await phone.listed(), ['quay']);
    expect(await phone.seen('harbor'), isEmpty);
    expect(await phone.seen('quay'), {'text', coverPath, 'map.png'});
    expect(
      phone.files.contents.keys.where((name) => name.contains('harbor')),
      isEmpty,
    );
    expect(jsonEncode(phone.store.data), isNot(contains('harbor')));
    expect(await phone.books.takeDropped(), isFalse);
  });

  for (final (name, answer) in <(String, http.Response Function())>[
    ('says yes', () => _json({'id': 'harbor'})),
    ('says something unknown', () => http.Response('<html>', 200)),
    ('has another reason', () => _json({'code': 'http_404'}, 404)),
    ('gives no reason', () => http.Response('', 404)),
    ('says no to downloads', () => _json({'code': 'download_denied'}, 403)),
    ('wants a sign-in', () => _json({'code': 'sign_in_required'}, 401)),
    (
      'says that the library refused the key',
      () => _json({'code': 'upstream_key_rejected'}, 401),
    ),
    ('is asked too often', () => _json({'code': 'slow_down'}, 429)),
    ('fails', () => _json({'code': 'internal'}, 500)),
    (
      'can’t reach the library',
      () => _json({'code': 'upstream_unavailable'}, 503),
    ),
    ('can’t be reached', () => throw http.ClientException('No connection')),
  ]) {
    test('nothing goes when the server $name', () async {
      final phone = await _shared(answer);
      await phone.downloads.reached();
      expect(await phone.listed(), unorderedEquals(['harbor', 'quay']));
      expect(await phone.seen('harbor'), {'text', coverPath, 'map.png'});
    });
  }

  testWidgets('the place of a kept book is tried again by itself after its '
      'library refused the key', (tester) async {
    var refuses = true;
    http.Response answer() => refuses
        ? _json({'code': 'upstream_key_rejected'}, 401)
        : _json({'id': 'harbor'});
    final phone = await _shared(answer, waiting: true)
      ..placeAnswer = (() => refuses ? answer() : null);
    addTearDown(phone.downloads.dispose);
    ApiFailure? told;
    phone.downloads.held = (refusal) => told = refusal;
    await phone.downloads.reached();
    expect(told?.code, 'upstream_key_rejected');
    expect(phone.written, isEmpty);
    refuses = false;
    await tester.pump(const Duration(seconds: 3));
    await tester.pump(const Duration(minutes: 16));
    expect(phone.written, hasLength(1));
    expect((await phone.books.open('harbor'))!.waiting, isFalse);
  });

  test('nothing goes when the answer was for another reader', () async {
    final phone = await _shared(_refusal, signedIn: 'ann');
    await phone.downloads.reached();
    expect(await phone.listed(), unorderedEquals(['harbor', 'quay']));
  });

  test('a place not sent yet waits without the book, and goes to the server '
      'once when the book opens again', () async {
    var open = false;
    final phone = await _shared(
      () => open ? _json({'id': 'harbor'}) : _refusal(),
      waiting: true,
    );
    await phone.keep('pier', waiting: true);
    await phone.downloads.reached();
    expect(await phone.listed(), unorderedEquals(['pier', 'quay']));
    expect(phone.written, hasLength(1));
    expect(phone.written.single, contains('edition-pier'));
    expect((await phone.books.open('pier'))!.waiting, isFalse);
    final left = phone.store.data.values.join();
    expect(left, isNot(contains('Text of harbor')));
    expect(left, isNot(contains('Title of harbor')));
    expect(UnsentWork.count(phone.stored).places, 1);

    await phone.downloads.reached();
    expect(phone.written, hasLength(1));

    open = true;
    await phone.downloads.reached();
    await phone.downloads.reached();
    expect(phone.written, hasLength(2));
    expect(phone.written.last, contains('edition-harbor'));
    expect(phone.written.last, contains('"offset":4'));
    expect(UnsentWork.count(phone.stored).places, 0);
  });

  test('a place read further elsewhere since then stays', () async {
    var open = false;
    final phone = await _shared(
      () => open ? _json({'id': 'harbor'}) : _refusal(),
      waiting: true,
    );
    await phone.downloads.reached();
    open = true;
    phone.revision = 7;
    await phone.downloads.reached();
    expect(phone.written, isEmpty);
    expect(UnsentWork.count(phone.stored).places, 0);
  });

  test('another reader on the same device never sends it', () async {
    final phone = await _shared(_refusal, waiting: true);
    await phone.downloads.reached();
    final next = _Phone({}, signedIn: 'ann', owner: 'ann', store: phone.store);
    phone.store.data['notes.lastReader'] = 'ann';
    await next.books.connect();
    await next.downloads.reached();
    expect(next.written, isEmpty);
    expect(UnsentWork.count(phone.stored).places, 1);
  });

  test('a key the phone can’t read never stops the other places', () async {
    final phone = _Phone({}, store: _Refusing('places.left.bob'));
    await phone.books.connect();
    await phone.keep('harbor', waiting: true);
    await phone.keep('quay', waiting: true);
    await phone.downloads.reached();
    expect(phone.written, hasLength(2));
    expect(UnsentWork.count(phone.stored).places, 0);
  });

  test('a book the phone can’t read never stops the other places', () async {
    final phone = _Phone({});
    await phone.books.connect();
    for (final id in ['harbor', 'pier', 'quay']) {
      await phone.keep(id, waiting: true);
    }
    phone.files.contents['book-harbor'] = 'torn';
    await phone.downloads.reached();
    expect(phone.written, hasLength(2));
    expect(UnsentWork.count(phone.stored).places, 1);
  });

  for (final (name, server, sent) in [
    ('has not moved', _place, true),
    ('is behind', {'href': 'a', 'offset': 9, 'revision': 8}, true),
    ('is further on', {'href': 'c', 'offset': 0, 'revision': 8}, false),
  ]) {
    test(
      'a place read before pointing the phone at another server is '
      '${sent ? 'sent' : 'let go'} on return when the server’s $name',
      () async {
        final phone = _Phone({});
        await phone.books.connect();
        await phone.keep(
          'harbor',
          waiting: true,
          place: {'href': 'b', 'offset': 2, 'revision': 3},
          chapters: ['a', 'b', 'c'],
        );
        await rememberOwner(phone.store, null);
        final away = _Phone(
          {},
          signedIn: 'ann',
          owner: 'elsewhere',
          store: phone.store,
          files: phone.files,
        );
        await away.books.connect();
        await away.downloads.reached();
        await away.keep('pier');
        expect(await away.listed(), ['pier']);
        expect(away.written, isEmpty);
        expect(UnsentWork.count(phone.stored).places, 1);

        await rememberOwner(phone.store, null);
        final back = _Phone({}, store: phone.store, files: phone.files)
          ..current = server;
        await back.books.connect();
        await back.downloads.reached();
        await back.downloads.reached();
        expect(back.written, sent ? hasLength(1) : isEmpty);
        if (sent) {
          expect(back.written.single, contains('edition-harbor'));
          expect(back.written.single, contains('"href":"b","offset":2'));
        }
        expect(UnsentWork.count(phone.stored).places, 0);
      },
    );
  }
}

class _Refusing extends MemoryStore {
  _Refusing(this.key);
  final String key;

  @override
  Future<void> access(List<String> keys, Mutation change) async {
    if (keys.contains(key)) throw const StorageFailure();
    await super.access(keys, change);
  }
}
