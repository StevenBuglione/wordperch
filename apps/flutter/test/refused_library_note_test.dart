import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/notes.dart';
import 'package:wordperch_playground/data/offline/notes.dart';
import 'package:wordperch_playground/data/offline/replay.dart';

import 'queue_fixture.dart';

const _note = <String, dynamic>{
  'id': 'n',
  'href': 'a.xhtml',
  'start': 1,
  'end': 5,
  'quote': 'lamp',
  'body': 'Who left it burning?',
};

void main() {
  for (final (status, code, said) in [
    (401, 'upstream_key_rejected', QueueTrouble.libraryNeeded),
    (503, 'reader_unavailable', QueueTrouble.noteWaiting),
    (404, 'book_not_found', QueueTrouble.noteWaiting),
  ]) {
    test('a new note answered with $code waits on the device and goes '
        'once', () async {
      var open = false;
      final stored = <String>[];
      final notes = Annotations(
        Api(
          Uri.parse('https://books.test'),
          client: MockClient((request) async {
            if (!open) return http.Response(jsonEncode({'code': code}), status);
            final body = jsonDecode(request.body) as Json;
            stored.add(body['body'] as String);
            return http.Response(
              jsonEncode({...body, 'bookId': 'b', 'revision': 1}),
              201,
            );
          }),
        ),
        'ann',
      );
      final queue = NoteQueue(
        MemoryStore(),
        'ann',
        () async => true,
        notes.submit,
      );
      notes.queue = queue;
      final told = <QueueTrouble>[];
      queue.notice = (notice) => told.add(notice.trouble);
      addTearDown(queue.dispose);

      final written = await notes.add('b', _note);
      await pumpEventQueue();
      expect(written.body, _note['body']);
      expect(told.first, said);
      expect(queue.waiting.single['id'], 'n');
      expect(stored, isEmpty);

      open = true;
      await queue.reload();
      await pumpEventQueue();
      await queue.reload();
      await pumpEventQueue();
      expect(stored, [_note['body']]);
      expect(queue.waiting, isEmpty);
    });
  }
}
