import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/kept_answers.dart';
import 'package:wordperch_playground/data/notes.dart';
import 'package:wordperch_playground/data/offline/notes.dart';

import 'queue_fixture.dart';

const book = 'harbour', answer = 'answer-1', body = 'The keeper signed both.';
const passage = <String, dynamic>{
  'href': 'c1.xhtml',
  'start': 4,
  'end': 20,
  'quote': 'the lamp was lit',
  'body': body,
  'chapter': 1,
};

class _Server {
  final stored = <String, Json>{};
  final merged = <String, String>{};
  final sent = <String>[];
  bool down = false, checksRevision = true;
  String? asked;
  void Function()? afterRead;

  Future<http.Response> reply(http.Request request) async {
    sent.add(request.method);
    if (down) throw http.ClientException('down');
    final id = request.url.pathSegments.last;
    switch (request.method) {
      case 'GET':
        final found = _json({'notes': stored.values.toList()});
        afterRead?.call();
        return found;
      case 'POST':
        final input = jsonDecode(request.body) as Json;
        final wanted = input['id'] as String;
        final held = stored[wanted] ?? stored[merged[wanted]];
        return _json(
          held ?? (stored[wanted] = {...input, 'bookId': book, 'revision': 1}),
          201,
        );
      case 'PATCH':
        return _json(edit(id, (jsonDecode(request.body) as Json)['body']));
      case 'DELETE':
        asked = request.url.queryParameters['expectedRevision'];
        final wrong = asked != null && asked != '${stored[id]?['revision']}';
        if (checksRevision && wrong) {
          return _json({'code': 'note_changed'}, 409);
        }
        stored.remove(id);
        return http.Response('', 204);
    }
    return http.Response('{}', 405);
  }

  Json edit(String id, Object? words) => stored[id] = {
    ...stored[id]!,
    'body': words,
    'revision': (stored[id]!['revision'] as int) + 1,
  };

  http.Response _json(Object value, [int status = 200]) => http.Response(
    jsonEncode(value),
    status,
    headers: {'content-type': 'application/json'},
  );
}

void main() {
  final id = KeptAnswers.idOf(answer);
  late _Server server;
  late Annotations notes;
  late KeptAnswers kept;

  setUp(() {
    server = _Server();
    notes = Annotations(
      Api(Uri.parse('https://books.test'), client: MockClient(server.reply)),
      'reader',
    );
    kept = KeptAnswers(notes);
  });

  NoteQueue queued() {
    final queue = NoteQueue(
      MemoryStore(),
      'https://books.test.reader',
      () async => false,
      notes.submit,
    );
    addTearDown(queue.dispose);
    return notes.queue = queue;
  }

  test(
    'a saved answer is one note, and its own tap can take it back',
    () async {
      final first = await kept.keep(book, answer, passage);
      expect(first.made, isTrue);
      expect(kept.of(book, answer), isNotNull);
      expect(await kept.undo(book, answer, body), isTrue);
      expect(server.stored, isEmpty);
      expect(kept.of(book, answer), isNull);
    },
  );

  test('a second save finds the same note and never offers to undo', () async {
    await kept.keep(book, answer, passage);
    final reopened = KeptAnswers(notes);
    final again = await reopened.keep(book, answer, passage);
    expect(again.made, isFalse);
    expect(server.stored.keys, [id]);
    expect(server.sent.where((method) => method == 'POST'), hasLength(1));
  });

  test('a merged note is never offered for undo', () async {
    server.stored['own'] = {
      ...passage,
      'id': 'own',
      'bookId': book,
      'body': 'My own words',
      'revision': 2,
    };
    server.merged[id] = 'own';
    final again = await kept.keep(book, answer, passage);
    expect(again.made, isFalse);
    expect(await kept.undo(book, answer, body), isTrue);
    expect(server.stored.keys, ['own']);
  });

  test('undo compares what the server has now', () async {
    await kept.keep(book, answer, passage);
    server.edit(id, '$body And I think he lied.');
    expect(kept.of(book, answer)!.revision, 1);
    expect(await kept.undo(book, answer, body), isFalse);
    expect(server.stored[id]!['body'], '$body And I think he lied.');
    expect(server.sent, isNot(contains('DELETE')));
    expect(kept.of(book, answer)!.revision, 2);
  });

  test('an edit that was put back still counts as the reader’s', () async {
    await kept.keep(book, answer, passage);
    server
      ..edit(id, 'Mine')
      ..edit(id, body);
    expect(await kept.undo(book, answer, body), isFalse);
    expect(server.stored, hasLength(1));
  });

  test('without the server undo deletes nothing, now or later', () async {
    final queue = queued();
    await kept.keep(book, answer, passage);
    server.down = true;
    await expectLater(
      kept.undo(book, answer, body),
      throwsA(isA<ApiFailure>()),
    );
    expect(queue.waiting, isEmpty);
    expect(server.stored, hasLength(1));
    expect(kept.of(book, answer), isNotNull);
  });

  test('losing the server after the check queues no delete', () async {
    final queue = queued();
    await kept.keep(book, answer, passage);
    server.afterRead = () => server.down = true;
    await expectLater(
      kept.undo(book, answer, body),
      throwsA(isA<ApiFailure>()),
    );
    expect(queue.waiting, isEmpty);
    expect(server.stored, hasLength(1));
  });

  test('an edit between the check and the delete is refused', () async {
    await kept.keep(book, answer, passage);
    server.afterRead = () {
      server
        ..afterRead = null
        ..edit(id, 'Mine');
    };
    expect(await kept.undo(book, answer, body), isFalse);
    expect(server.stored[id]!['body'], 'Mine');
    expect(kept.of(book, answer)!.body, 'Mine');
  });

  test('undo still works on a server that ignores the revision', () async {
    server.checksRevision = false;
    await kept.keep(book, answer, passage);
    expect(await kept.undo(book, answer, body), isTrue);
    expect(server.asked, '1');
    expect(server.stored, isEmpty);
  });

  test('deleting a note in the notebook asks for no revision', () async {
    await kept.keep(book, answer, passage);
    await notes.remove(kept.of(book, answer)!);
    expect(server.asked, isNull);
    expect(server.stored, isEmpty);
  });

  test('a save that waits for the server offers no undo', () async {
    final queue = queued();
    server.down = true;
    final waiting = await kept.keep(book, answer, passage);
    expect(waiting.made, isFalse);
    expect(queue.waiting, hasLength(1));
    expect(kept.of(book, answer), isNotNull);
  });

  test('the mark follows edits and deletions made elsewhere', () async {
    await kept.keep(book, answer, passage);
    await notes.edit(kept.of(book, answer)!, 'Mine');
    expect(kept.of(book, answer)!.body, 'Mine');
    await notes.remove(kept.of(book, answer)!);
    expect(kept.of(book, answer), isNull);
  });

  test(
    'reopening finds what was saved, and a failed read claims nothing',
    () async {
      await kept.keep(book, answer, passage);
      final reopened = KeptAnswers(notes);
      server.down = true;
      await reopened.look(book);
      expect(reopened.of(book, answer), isNull);
      server.down = false;
      await reopened.look(book);
      expect(reopened.of(book, answer), isNotNull);
    },
  );
}
