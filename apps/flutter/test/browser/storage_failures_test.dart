@TestOn('browser')
library;

import 'package:flutter_test/flutter_test.dart';
import 'package:web/web.dart' as web;
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/offline/notes.dart';
import 'package:wordperch_playground/data/offline/storage.dart';
import 'package:wordperch_playground/data/offline/storage_web.dart';
import 'package:wordperch_playground/data/web_settings.dart' as settings;

import '../support/browser_queues.dart';

void main() {
  late BrowserQueues queues;
  setUp(() {
    web.window.localStorage.clear();
    queues = BrowserQueues()..install();
  });

  test('a change that is refused fails with its own reason', () async {
    final store = PlatformStore();
    await expectLater(
      store.access(['a'], (_) => throw const StorageFailure()),
      throwsA(isA<StorageFailure>()),
    );
    await expectLater(
      store.access(['a'], (_) => throw const FormatException('torn')),
      throwsA(isA<FormatException>()),
    );
  });

  test('work done in turn fails with its own reason', () async {
    await expectLater(
      PlatformStore().sendInTurn(
        'books',
        () async => throw const ApiFailure(409, 'changed'),
      ),
      throwsA(isA<ApiFailure>().having((e) => e.status, 'status', 409)),
    );
  });

  test('a browser that keeps nothing is a storage failure', () async {
    queues.browser = Browser.refuses;
    final store = PlatformStore();
    await expectLater(
      store.access(['a'], (_) {}),
      throwsA(isA<StorageFailure>()),
    );
    await expectLater(
      store.sendInTurn('books', () async {}),
      throwsA(isA<StorageFailure>()),
    );
  });

  String? page(String key) => web.window.localStorage.getItem('wordperch.$key');
  Future<String?> kept(String key) async {
    String? found;
    await PlatformStore().access([key], (bucket) => found = bucket[key]);
    return found;
  }

  Future<void> save(String key, String? value) =>
      PlatformStore().access([key], (bucket) => bucket[key] = value);

  const notes = 'notes.waiting.reader';

  test('page storage lost in a crash is made good from the database', () async {
    await save(notes, '["a"]');
    expect(page(notes), '["a"]');
    web.window.localStorage.clear();
    expect(await kept(notes), '["a"]');
    expect(page(notes), '["a"]');
  });

  test('a removal lost in a crash is made good too', () async {
    await save(notes, '["a"]');
    final before = {
      for (final key in [notes, 'offline.copied']) key: page(key)!,
    };
    await save(notes, null);
    before.forEach(
      (key, value) => web.window.localStorage.setItem('wordperch.$key', value),
    );
    expect(await kept(notes), isNull);
    expect(page(notes), isNull);
  });

  test('what an older build left is carried over once', () async {
    web.window.localStorage.setItem('wordperch.$notes', '["old"]');
    queues.olderBuildWrote = true;
    expect(await kept(notes), '["old"]');
    web.window.localStorage.setItem('wordperch.$notes', '["stray"]');
    expect(await kept(notes), '["old"]');
  });

  NoteQueue queue() => NoteQueue(
    PlatformStore(),
    'reader',
    () async => false,
    (_) async => null,
  );
  final note = {
    'id': 'one',
    'href': 'chapter',
    'start': 0,
    'end': 4,
    'quote': 'Mara',
    'body': 'Mine',
  };

  test('a note deleted here does not come back from an older build', () async {
    final before = queue();
    await before.add('book', note);
    final stale = {
      for (final key in [notes, 'offline.copied']) key: page(key)!,
    };
    await before.delete('book', 'one', 'Mine');
    expect(before.waiting, isEmpty);
    stale.forEach(
      (key, value) => web.window.localStorage.setItem('wordperch.$key', value),
    );
    queues.olderBuildWrote = true;
    final after = queue();
    await after.storage.refresh();
    expect(after.waiting, isEmpty);
  });

  test('a note deleted in the older build stays deleted', () async {
    await queue().add('book', note);
    web.window.localStorage.removeItem('wordperch.$notes');
    queues.olderBuildWrote = true;
    final after = queue();
    await after.storage.refresh();
    expect(after.waiting, isEmpty);
  });

  test(
    'without a database a change stays on the page, and moves later',
    () async {
      queues.browser = Browser.hasNoDatabase;
      await save(notes, '["a"]');
      expect(await kept(notes), '["a"]');
      expect(queues.entries, isEmpty);
      queues.browser = Browser.keeps;
      expect(await kept(notes), '["a"]');
      web.window.localStorage.clear();
      expect(await kept(notes), '["a"]');
    },
  );

  test('settings and waiting places keep their own homes', () async {
    const waiting = 'reader.waiting.reader';
    await settings.write({'reader.wpm': '300', waiting: '{"book":{}}'});
    expect(queues.entries.keys, contains('entry:$waiting'));
    expect(queues.entries.keys, isNot(contains('entry:reader.wpm')));
    web.window.localStorage.removeItem('wordperch.$waiting');
    expect(await settings.read(['reader.wpm', waiting]), {
      'reader.wpm': '300',
      waiting: '{"book":{}}',
    });
  });
}
