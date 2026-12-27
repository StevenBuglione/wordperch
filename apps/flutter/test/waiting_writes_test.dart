import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/offline/left_finishes.dart';
import 'package:wordperch_playground/data/offline/left_places.dart';
import 'package:wordperch_playground/data/offline/notes.dart';
import 'package:wordperch_playground/data/waiting_places.dart';
import 'package:wordperch_playground/domain/waiting_writes.dart';

import 'queue_fixture.dart';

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

  test('a refusal nobody knows holds up only its own note, and it is tried '
      'again later', () async {
    ApiFailure? refusal = const ApiFailure(403, 'a_code_from_tomorrow');
    final sent = <String>[];
    final queue = NoteQueue(MemoryStore(), 'ann', () async => true, (op) async {
      if (refusal case final refusal? when op['id'] == 'first') {
        throw refusal;
      }
      sent.add(op['id'] as String);
      return {...op, 'revision': 3};
    });
    addTearDown(queue.dispose);
    await queue.add('harbor', _note, attempted: true);
    await queue.add('harbor', {..._note, 'id': 'second'}, attempted: true);
    await queue.send();
    expect(sent, ['second']);
    expect(queue.waiting.single['id'], 'first');
    expect(queue.pending, isFalse);
    refusal = null;
    await queue.reload();
    await pumpEventQueue();
    expect(sent, ['second', 'first']);
    expect(queue.waiting, isEmpty);
  });
}
