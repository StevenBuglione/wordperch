import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/offline/note_overlay.dart';
import 'package:wordperch_playground/data/offline/notes.dart';
import 'package:wordperch_playground/data/offline/replay.dart';
import 'package:wordperch_playground/data/offline/storage.dart';
import 'package:wordperch_playground/reader/components.dart' show humanError;

import 'queue_fixture.dart';

const who = 'https://books.test.reader.a';
const legacy = 'notes.waiting';
const key = '$legacy.$who';
const input = <String, dynamic>{
  'id': 'n',
  'href': 'c.xhtml',
  'start': 1,
  'end': 2,
  'quote': 'q',
  'body': 'old',
  'chapter': 2,
};
const annotation = <String, dynamic>{...input, 'bookId': 'b', 'revision': 2};
const change = <String, dynamic>{
  'id': 'n',
  'bookId': 'b',
  'body': 'mine',
  'kind': 'change',
  'expectedRevision': 2,
};
void main() {
  late MemoryStore store;
  late NoteQueue queue;
  late bool signedIn;
  late List<Json> calls;
  Future<Json?> Function(Json change)? respond;
  setUp(() {
    signedIn = true;
    respond = null;
    calls = [];
    store = MemoryStore();
    queue = NoteQueue(store, who, () async => signedIn, (op) async {
      calls.add(op);
      if (respond != null) return respond!(op);
      return op['kind'] == 'delete'
          ? null
          : {
              ...annotation,
              'id': op['id'],
              'body': op['body'] ?? 'old',
              'revision': 3,
            };
    });
    addTearDown(queue.dispose);
  });
  test(
    'a note waits while the reader has no library, whatever the server calls it',
    () async {
      await queue.add('b', input);
      for (final code in ['no_library', 'reader_unavailable']) {
        respond = (_) async =>
            throw ApiFailure(code == 'no_library' ? 409 : 503, code);
        await queue.send();
        expect(queue.waiting.single['id'], 'n', reason: code);
      }
      respond = null;
      await queue.send();
      expect(queue.waiting, isEmpty);
      expect(
        humanError(const ApiFailure(409, 'no_library')),
        'This account has no library yet. Add books or connect a library first.',
      );
    },
  );
  test(
    'an unseen add can be revised or cancelled without sending it',
    () async {
      await queue.add('b', input);
      await queue.add('b', input);
      expect(queue.waiting, hasLength(1));
      await queue.change('b', 'n', 'local', 1, 'old');
      expect(queue.waiting.single['input'], {...input, 'body': 'local'});
      expect(queue.overBook('b', []).single['body'], 'local');
      final row = queue.overNotebook([], (chapter) => '$chapter').single;
      expect(row['kind'], 'note');
      expect(row['href'], 'c.xhtml#1');
      await queue.delete('b', 'n', 'local');
      expect(store.data[key], isNull);
    },
  );
  test(
    'a create with a missing reply survives later changes, edits coalesce at the first base',
    () async {
      await queue.add('b', input, attempted: true);
      await queue.change('b', 'n', 'one', 1, 'old');
      await queue.change('b', 'n', 'two', 2, 'one');
      expect(queue.waiting.length, 2);
      expect(queue.waiting.last['expectedRevision'], 1);
      expect(queue.waiting.last['body'], 'two');
      await queue.send();
      expect(calls.map((v) => v['kind']), ['add', 'change']);
      expect(queue.waiting, isEmpty);
      expect(queue.overBook('b', [annotation]).single['body'], 'two');
      expect(
        queue.overBook('b', [
          {...annotation, 'revision': 4},
        ]).single['body'],
        'old',
      );
    },
  );
  test(
    'concurrent edits survive and stale removal cannot erase a different edit',
    () async {
      await queue.change('b', 'n', 'one', 2, 'old');
      await queue.change('b', 'n', 'two', 2, 'old');
      await expectLater(
        queue.delete('b', 'n', 'one'),
        throwsA(isA<StorageFailure>()),
      );
      expect(queue.waiting.map((v) => v['body']), ['one', 'two']);
      await queue.delete('b', 'n', 'two');
      expect(queue.waiting.single['kind'], 'delete');
      expect(queue.overBook('b', [annotation]), isEmpty);
      respond = (v) async => throw const ApiFailure(404, 'note_not_found');
      final alerts = <QueueNotice>[];
      queue.notice = alerts.add;
      await queue.send();
      expect(queue.waiting, isEmpty);
      expect(alerts, isEmpty);
    },
  );
  test('notes on a book that can’t be opened wait for it, hold up nothing '
      'else and go once', () async {
    final alerts = <QueueNotice>[];
    queue.notice = alerts.add;
    var open = false;
    final sent = <String>[];
    respond = (op) async {
      if (op['bookId'] == 'b' && !open) {
        throw const ApiFailure(404, 'book_not_found');
      }
      sent.add(op['operation'] as String);
      return {...annotation, 'id': op['id'], 'bookId': op['bookId']};
    };
    await queue.add('b', input);
    await queue.add('b', {...input, 'id': 'second'});
    await queue.add('c', {...input, 'id': 'other'});
    await queue.send();
    expect(queue.waiting.map((op) => op['id']), ['n', 'second']);
    expect(sent, hasLength(1));
    expect(queue.pending, isFalse);
    expect(alerts, [(trouble: QueueTrouble.notesClosed, count: 1)]);

    await queue.reload();
    await pumpEventQueue();
    expect(queue.waiting, hasLength(2));
    expect(alerts, hasLength(1));

    open = true;
    await queue.reload();
    await pumpEventQueue();
    await queue.reload();
    await pumpEventQueue();
    expect(queue.waiting, isEmpty);
    expect(sent.toSet(), hasLength(3));
    expect(sent, hasLength(3));
    expect(alerts, hasLength(1));
  });
  test(
    'keep mine applies at the fetched revision, conflict blocks only this note',
    () async {
      await queue.change('b', 'n', 'mine', 2, 'old');
      await queue.change('b', 'm', 'other', 2, 'old');
      respond = (op) async {
        if (op['id'] == 'n' && op['expectedRevision'] == 2) {
          throw const ApiFailure(409, 'note_changed');
        }
        return {...annotation, 'id': op['id'], 'revision': 5};
      };
      await queue.send();
      final conflict = queue.conflict('n')!;
      expect(queue.waiting, hasLength(1));
      expect(queue.pending, isFalse);
      await expectLater(
        queue.resolve({...conflict, 'body': 'wrong'}),
        throwsA(isA<StorageFailure>()),
      );
      await queue.resolve(conflict, mineAt: 4);
      await Future<void>.delayed(Duration.zero);
      expect(calls.last['expectedRevision'], 4);
      expect(calls.last['operation'], isNot(conflict['operation']));
      expect(queue.waiting, isEmpty);
    },
  );
  test('keep synced does not upload a conflicting document', () async {
    await queue.change('b', 'n', 'mine', 2, 'old', conflict: true);
    await queue.resolve(queue.conflict('n')!);
    expect(queue.waiting, isEmpty);
    expect(calls, isEmpty);
  });
  test(
    'signed-out and damaged stores never transfer unknown older notes',
    () async {
      store.data[legacy] = jsonEncode([
        {...change, 'expectedRevision': null},
      ]);
      signedIn = false;
      await expectLater(queue.recover(), throwsA(isA<ApiFailure>()));
      expect(store.data[key], isNull);
      signedIn = true;
      store.data[key] = '[{}]';
      await expectLater(queue.recover(), throwsA(isA<StorageFailure>()));
      expect(store.data[legacy], isNotNull);
      store.data.remove(key);
      await queue.recover();
      expect(queue.conflict('n'), isNotNull);
      expect(calls, isEmpty);
      expect(store.data[legacy], isNull);
    },
  );
  test(
    'retry preserves operation, other tabs can append during upload',
    () async {
      store.data[key] = jsonEncode([change]);
      respond = (entry) async =>
          throw const ApiFailure(409, 'checkpoint_reader_changed');
      await queue.send();
      final op = calls.single['operation'];
      expect(op, isA<String>());
      final other = {...change, 'id': 'new'};
      respond = (entry) async {
        if (entry['id'] == 'new') throw const ApiFailure(503, 'offline');
        store.data[key] = jsonEncode([entry, other]);
        return annotation;
      };
      await queue.send();
      expect(calls[1]['operation'], op);
      expect(queue.waiting.single['id'], 'new');
    },
  );
  test(
    'changing accounts before and during replay keeps the queue intact',
    () async {
      signedIn = false;
      await queue.change('b', 'n', 'mine', 2, 'old');
      await queue.send();
      expect(calls, isEmpty);
      signedIn = true;
      final pending = Completer<Json>();
      final q = NoteQueue(store, who, () async => true, (v) => pending.future);
      final run = q.send();
      await Future<void>.delayed(Duration.zero);
      q.dispose();
      pending.complete(annotation);
      await run;
      await queue.storage.refresh();
      expect(queue.waiting.single['body'], 'mine');
    },
  );
}
