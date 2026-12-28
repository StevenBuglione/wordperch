import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/offline/downloads.dart';
import 'package:wordperch_playground/data/offline/left_finishes.dart';
import 'package:wordperch_playground/data/offline/left_places.dart';
import 'package:wordperch_playground/data/offline/note_overlay.dart';
import 'package:wordperch_playground/data/offline/notes.dart';
import 'package:wordperch_playground/data/offline/replay.dart';
import 'package:wordperch_playground/data/offline/saved_books.dart';
import 'package:wordperch_playground/data/waiting_places.dart';
import 'package:wordperch_playground/domain/waiting_writes.dart';

import 'queue_fixture.dart';
import 'support/two_readers.dart';

final _shared =
    jsonDecode(
          File('../../tests/fixtures/waiting-writes.json').readAsStringSync(),
        )
        as Json;
final _ends = (_shared['neverStorable'] as List).cast<String>().toSet();
final _answered = RegExp(
  r'(?:Failure\(|(?:error|json)\(\s*[\w:]+,)\s*"([a-z][a-z0-9_]+)"',
);
final _listed = RegExp('"([a-z][a-z0-9_]+)"');
final _every = {
  for (final file in Directory('../../crates').listSync(recursive: true))
    if (file is File && file.path.endsWith('.rs'))
      for (final found
          in (file.path.endsWith('http/src/api/failure.rs')
                  ? _listed
                  : _answered)
              .allMatches(file.readAsStringSync()))
        found[1]!,
  'a_code_from_tomorrow',
};
const _statuses = [400, 401, 403, 404, 409, 422, 429, 500, 503];

const Json _note = {
  'id': 'first',
  'href': 'c.xhtml',
  'start': 1,
  'end': 2,
  'quote': 'q',
  'body': 'Whose lamp?',
  'chapter': 2,
};

class _Server {
  ApiFailure? refusal;
  final writes = <String>[];

  late final api = _api();
  late final tv = _api(isDisplay: true);

  Api _api({bool isDisplay = false}) => Api(
    Uri.parse('https://example.test'),
    isDisplay: isDisplay,
    client: MockClient((request) async {
      if (request.method == 'GET') return http.Response('', 204);
      writes.add(request.url.path);
      if (refusal case final refusal?) {
        return http.Response(
          jsonEncode({'code': refusal.code}),
          refusal.status,
          headers: {'content-type': 'application/json'},
        );
      }
      final Json place = {'href': 'c', 'offset': 7, 'revision': 1};
      return http.Response(
        jsonEncode(isDisplay ? {'saved': true, 'checkpoint': place} : place),
        200,
        headers: {'content-type': 'application/json'},
      );
    }),
  );
}

void main() {
  test('the app and the server agree on what ends the wait', () {
    expect(_every.length, greaterThan(450));
    expect(_every, containsAll(_ends));
    for (final code in _every) {
      expect(
        neverStorable(ApiFailure(409, code)),
        _ends.contains(code),
        reason: code,
      );
    }
  });

  void everyAnswer(String what, Future<bool> Function(_Server server) leaves) =>
      test('$what leaves the queue only when it can never be stored', () async {
        for (final code in _every) {
          for (final status in _statuses) {
            final ends = status < 500 && _ends.contains(code);
            if (_ends.contains(code) && (status == 401 || status >= 429)) {
              continue;
            }
            final server = _Server()..refusal = ApiFailure(status, code);
            expect(await leaves(server), ends, reason: '$status $code');
            expect(server.writes, isNotEmpty, reason: '$status $code');
          }
        }
        expect(await leaves(_Server()), isTrue, reason: 'it was stored');
      });

  Future<bool> note(_Server server, Json op) async {
    final queue = NoteQueue(MemoryStore(), 'ann', () async => true, (
      sent,
    ) async {
      server.writes.add(sent['kind'] as String? ?? 'add');
      if (server.refusal case final refusal?) throw refusal;
      return sent['kind'] == 'delete' ? null : {...sent, 'revision': 3};
    });
    await queue.add('harbor', op, attempted: true);
    await queue.send();
    final left = queue.waiting.isEmpty;
    queue.dispose();
    return left;
  }

  everyAnswer('a note', (server) => note(server, _note));

  everyAnswer('a finished mark', (server) async {
    final store = MemoryStore();
    final finishes = LeftFinishes(store, 'ann');
    await finishes.keep('harbor', over: true, at: DateTime(2026));
    await finishes.send(
      server.api,
      refused: (_) async => false,
      mine: () async => true,
    );
    return !store.data.values.nonNulls.any((kept) => kept.contains('harbor'));
  });

  everyAnswer('a place in a book that is not kept', (server) async {
    final places = LeftPlaces(MemoryStore(), 'ann', server.api, 'ann');
    await places.leave(
      'harbor',
      'one',
      (href: 'c', offset: 7, revision: 0, device: null, at: null),
      order: const ['a', 'c'],
      finished: false,
    );
    await places.send(refused: (_) async => false, mine: () async => true);
    return !await places.holds('harbor');
  });

  everyAnswer('a place on the TV', (server) async {
    final waiting = DeviceStorage(
      {},
    ).isolate(() => WaitingPlaces(server.tv, 'ann'));
    await waiting.keep(
      'harbor',
      edition: 'one',
      href: 'c',
      offset: 7,
      revision: 0,
    );
    await waiting.send();
    return await waiting.of('harbor') == null;
  });

  NoteQueue queueOf(
    ApiFailure? Function(String id) refusal,
    List<String> tried, {
    List<QueueNotice>? told,
  }) {
    final queue = NoteQueue(MemoryStore(), 'ann', () async => true, (op) async {
      tried.add(op['id'] as String);
      if (refusal(op['id'] as String) case final refusal?) throw refusal;
      return {...op, 'revision': 3};
    })..notice = told?.add;
    addTearDown(queue.dispose);
    return queue;
  }

  testWidgets('a refusal nobody knows holds up only its own note, and it is '
      'tried again later', (tester) async {
    ApiFailure? refusal = const ApiFailure(403, 'a_code_from_tomorrow');
    final tried = <String>[];
    final queue = queueOf((id) => id == 'first' ? refusal : null, tried);
    await queue.add('harbor', _note, attempted: true);
    await queue.add('harbor', {..._note, 'id': 'second'}, attempted: true);
    queue.sync();
    await tester.pump();
    expect(tried, ['first', 'second']);
    expect(queue.waiting.single['id'], 'first');
    refusal = null;
    await tester.pump(const Duration(seconds: 3));
    expect(tried, ['first', 'second', 'first']);
    expect(queue.waiting, isEmpty);
  });

  testWidgets('a refused note is tried less and less often, stays in sight and '
      'can be deleted', (tester) async {
    final tried = <String>[], told = <QueueNotice>[];
    final queue = queueOf(
      (_) => const ApiFailure(401, 'upstream_key_rejected'),
      tried,
      told: told,
    );
    await queue.add('harbor', _note, attempted: true);
    queue.sync();
    await tester.pump();
    expect(told, [(trouble: QueueTrouble.libraryNeeded, count: 1)]);
    for (var minute = 0; minute < 60; minute++) {
      await tester.pump(const Duration(minutes: 1));
    }
    expect(tried.length, inInclusiveRange(8, 14));
    for (var day = 0; day < 24 * 60; day++) {
      await tester.pump(const Duration(minutes: 1));
    }
    expect(tried.length, lessThan(14 + 24 * 4 + 1));
    expect(told, hasLength(1));
    expect(queue.waiting.single['id'], 'first');
    expect(queue.overBook('harbor', const <Json>[]).single['id'], 'first');
    await queue.delete('harbor', 'first', 'Whose lamp?');
    expect(queue.overBook('harbor', const <Json>[]), isEmpty);
  });

  testWidgets('a server that is only away is asked every half minute, as '
      'before', (tester) async {
    final tried = <String>[], told = <QueueNotice>[];
    final queue = queueOf(
      (_) => const ApiFailure(0, 'network'),
      tried,
      told: told,
    );
    await queue.add('harbor', _note, attempted: true);
    queue.sync();
    for (var second = 0; second < 600; second++) {
      await tester.pump(const Duration(seconds: 1));
    }
    expect(tried.length, greaterThan(20));
    expect(told, isEmpty);
  });

  testWidgets('the wait the server asks for is kept, even when another note '
      'is written', (tester) async {
    ApiFailure? refusal = const ApiFailure(
      429,
      'request_rate_limited',
      wait: Duration(seconds: 50),
    );
    final tried = <String>[];
    final queue = queueOf((_) => refusal, tried);
    await queue.add('harbor', _note, attempted: true);
    queue.sync();
    await tester.pump();
    refusal = null;
    await queue.add('harbor', {..._note, 'id': 'second'}, attempted: true);
    queue.sync();
    await tester.pump(const Duration(seconds: 49));
    expect(tried, ['first']);
    await tester.pump(const Duration(seconds: 2));
    expect(tried, ['first', 'first', 'second']);
    expect(queue.waiting, isEmpty);
  });

  test('the app reads why it has to wait, and for how long', () async {
    final api = Api(
      Uri.parse('https://example.test'),
      client: MockClient(
        (_) async => http.Response(
          '{"code":"reader_unavailable","because":"upstream_key_rejected",'
          '"refused":401}',
          503,
          headers: {'retry-after': '7'},
        ),
      ),
    );
    addTearDown(api.close);
    await expectLater(
      api.get(Operation.readerAddNote, path: {'id': 'harbor'}, body: _note),
      throwsA(
        isA<ApiFailure>()
            .having((e) => e.status, 'status', 401)
            .having((e) => e.libraryRejected, 'the library refused', isTrue)
            .having((e) => e.wait, 'wait', const Duration(seconds: 7)),
      ),
    );
  });

  test('the TV leaves a refused place alone for longer and longer', () async {
    final server = _Server()
      ..refusal = const ApiFailure(401, 'upstream_key_rejected');
    var now = DateTime(2026);
    final waiting = DeviceStorage(
      {},
    ).isolate(() => WaitingPlaces(server.tv, 'ann', now: () => now));
    await waiting.keep(
      'harbor',
      edition: 'one',
      href: 'c',
      offset: 7,
      revision: 0,
    );
    for (var minute = 0; minute < 120; minute++) {
      await waiting.send();
      now = now.add(const Duration(minutes: 1));
    }
    expect(server.writes.length, inInclusiveRange(9, 13));
    server.refusal = null;
    now = now.add(const Duration(minutes: 15));
    await waiting.send();
    expect(await waiting.of('harbor'), isNull);
  });

  testWidgets('a refused finished mark is tried again by itself, less and less '
      'often, and goes once', (tester) async {
    var refused = true, marks = 0;
    final told = <ApiFailure>[];
    final api = Api(
      Uri.parse('https://example.test'),
      client: MockClient((request) async {
        if (request.url.path.endsWith('/me')) {
          return http.Response(
            '{"id":"ann","role":"reader","name":"Ann","permissions":{}}',
            200,
          );
        }
        if (request.method == 'GET') return http.Response('{}', 200);
        marks++;
        return refused
            ? http.Response(
                '{"code":"reader_unavailable",'
                '"because":"upstream_key_rejected","refused":401}',
                503,
              )
            : http.Response('{}', 200);
      }),
    );
    final downloads = Downloads(
      SavedBooks(MemoryStore(), ShelfFiles(), 'ann'),
      api,
      'ann',
      allowed: false,
    )..held = told.add;
    addTearDown(downloads.dispose);
    await downloads.finishes.keep('harbor', over: true, at: DateTime(2026));
    unawaited(downloads.sendPlaces());
    for (var minute = 0; minute < 60; minute++) {
      await tester.pump(const Duration(minutes: 1));
    }
    expect(marks, inInclusiveRange(8, 14));
    expect(told.first.libraryRejected, isTrue);
    refused = false;
    final before = marks;
    for (var minute = 0; minute < 60; minute++) {
      await tester.pump(const Duration(minutes: 1));
    }
    expect(marks, before + 1);
  });
}
