import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/edition.dart';
import 'package:wordperch_playground/data/offline/book_files.dart';
import 'package:wordperch_playground/data/offline/book_files_host.dart';
import 'package:wordperch_playground/data/offline/downloads.dart';
import 'package:wordperch_playground/data/offline/saved_books.dart';
import 'package:wordperch_playground/data/offline/saved_copy.dart';
import 'package:wordperch_playground/data/offline/storage.dart';
import 'package:wordperch_playground/data/progress.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/reader/ready_chapter.dart';

import 'package:wordperch_playground/studio/library.dart';

import 'queue_fixture.dart';
import 'reader_ui_test.dart' show fixture;

class FakeFiles implements BookFiles {
  final data = <String, String>{};
  String? fail;
  @override
  Future<String?> read(String name) async => data[name];
  @override
  Future<void> remove(String name) async {
    data.remove(name);
  }

  @override
  Future<void> put(String name, String contents) async {
    if (name == fail) throw const StorageFailure();
    data[name] = contents;
  }
}

const owner = 'https://example.test.reader.u';
final book = CatalogBook.fromJson({
  'id': 'test',
  'title': 'The Lantern',
  'library': 'Stories',
});
Checkpoint at(int offset, {String href = 'a', int revision = 1}) =>
    (href: href, offset: offset, revision: revision, device: null, at: null);
void main() {
  late MemoryStore store;
  late FakeFiles files;
  late SavedBooks shelf;
  Downloads downloads(Api api) => Downloads(shelf, api, 'u', allowed: true);
  Future<void> save([Api? api]) =>
      downloads(api ?? fixture()).save(book, 700, (_) {});
  setUp(() {
    store = MemoryStore()..data['notes.lastReader'] = owner;
    files = FakeFiles();
    shelf = SavedBooks(store, files, owner);
  });

  test(
    'borrowed books permit neither manual nor automatic saved copies',
    () async {
      final borrowed = CatalogBook.fromJson({
        'id': 'test',
        'library': 'Stories',
        'title': 'The Lantern',
        'loan': {
          'id': 'loan',
          'lender': 'Gale',
          'dueAt': 34567,
          'canRenew': false,
        },
      });
      final edition = await Editions(fixture()).prepare('test');
      final network = <String>[];
      final client = downloads(
        fixture(
          intercept: (r) async {
            network.add(r.url.path);
            return null;
          },
        ),
      );
      await expectLater(
        client.save(borrowed, 700, (_) {}),
        throwsA(isA<ApiFailure>()),
      );
      await client.keepCurrent(borrowed, edition, at(10));
      expect(network, isEmpty);
      expect(files.data, isEmpty);
      expect(await shelf.list(), isEmpty);
    },
  );

  test(
    'shelf book without loan metadata cannot cache a borrowed edition',
    () async {
      final api = fixture(
        intercept: (r) async {
          if (r.url.path.endsWith('/detail')) {
            return http.Response(
              jsonEncode({
                'book': {
                  'loan': {'id': 'l'},
                },
              }),
              200,
            );
          }
          return null;
        },
      );
      await expectLater(save(api), throwsA(isA<ApiFailure>()));
      await downloads(
        api,
      ).keepCurrent(book, await Editions(api).prepare(book.id), at(0));
      expect(files.data, isEmpty);
    },
  );
  test('native files replace only inside the saved folder', () async {
    final root = await Directory.systemTemp.createTemp();
    addTearDown(() => root.delete(recursive: true));
    final disk = DeviceFiles(support: Future.value(root));
    await disk.put('book-Ab_1', 'α');
    await disk.put('book-Ab_1', 'β');
    expect(await disk.read('book-Ab_1'), 'β');
    expect(await File('${root.path}/saved/book-Ab_1').readAsString(), 'β');
    await expectLater(disk.read('book-../a'), throwsArgumentError);
    await disk.remove('book-Ab_1');
    expect(await disk.read('book-Ab_1'), isNull);
  });

  test(
    'an offline passage visit keeps the previous position until a move',
    () async {
      await save();
      final api = fixture(
        intercept: (r) async => throw http.ClientException('offline'),
      );
      final original = (await shelf.open('test'))!;
      final session = await ReadingSession.open(
        api,
        'u',
        'test',
        'a#14',
        downloads: downloads(api),
        book: book,
      );
      addTearDown(session.dispose);
      expect(session.offset, 14);
      expect(session.changed, isFalse);
      expect(await session.save(), isTrue);
      final after = (await shelf.open('test'))!;
      expect(after.place, original.place);
      expect(after.waiting, original.waiting);
      session.seek(20);
      expect(await session.save(), isTrue);
      final moved = (await shelf.open('test'))!;
      expect(moved.place?.offset, 20);
      expect(moved.waiting, isTrue);
    },
  );

  test(
    'offline reader resumes local place and keeps positions without read ranges',
    () async {
      await save();
      final api = fixture(
        intercept: (r) async => throw http.ClientException('offline'),
      );
      final session = await ReadingSession.open(
        api,
        'u',
        'test',
        null,
        downloads: downloads(api),
        book: book,
      );
      expect(session.text, startsWith('A book lies'));
      session.seek(7);
      expect(await session.save(), isTrue);
      session.dispose();
      final copy = (await shelf.open('test'))!;
      expect(copy.place?.offset, 7);
      expect(copy.waiting, isTrue);
      expect(await shelf.remove(), 1);
      expect(await shelf.remove('test'), 1);
      expect((await shelf.list()).single.waiting, isTrue);
      final replay = await ReadingSession.open(
        api,
        'u',
        'test',
        null,
        downloads: downloads(api),
        offline: true,
      );
      expect(replay.offset, 7);
      replay.dispose();
    },
  );

  test(
    'unlisted saved positions are recovered, never overwritten by another download',
    () async {
      await save();
      final raw = jsonDecode(files.data['book-test']!) as Json;
      files.data['book-test'] = jsonEncode({
        ...raw,
        'place': encodePlace(at(5)),
        'placeUnsent': true,
      });
      store.data.remove('saved.placesListed');
      expect((await shelf.list()).single.waiting, isTrue);
      expect(store.data['saved.placesListed'], '1');
      await expectLater(save(), throwsA(isA<ApiFailure>()));
      expect((await shelf.open('test'))!.place, at(5));
      expect(await lastReader(store, Uri.parse('https://other.test')), isNull);
      final other = SavedBooks(
        store,
        files,
        'https://example.test.reader.another',
      );
      expect(await other.connect(), isFalse);
      expect(store.data['notes.lastReader'], owner);
      await rememberOwner(store, null);
      expect(await other.connect(), isFalse);
      expect(store.data['notes.lastReader'], isNull);
      await expectLater(shelf.open('test'), throwsA(isA<StorageFailure>()));
      expect(await downloads(fixture()).sendPlaces(), 0);
    },
  );

  test(
    'corrupt index and damaged text do not produce a replacement or a reader',
    () async {
      await save();
      final json = jsonDecode(files.data['book-test']!) as Json;
      (json['texts'] as Map)['b'] = 'altered';
      files.data['book-test'] = jsonEncode(json);
      final api = fixture();
      await expectLater(
        ReadingSession.open(
          api,
          'u',
          'test',
          null,
          downloads: downloads(api),
          offline: true,
        ),
        throwsA(isA<ApiFailure>()),
      );
      store.data['saved.books'] = '{';
      await expectLater(shelf.remove(), throwsFormatException);
      expect(store.data['saved.books'], '{');
      expect(files.data, contains('book-test'));
    },
  );

  test('a denial is not a request for an offline copy', () async {
    await save();
    for (final status in [401, 403, 404]) {
      final api = fixture(intercept: (r) async => http.Response('{}', status));
      await expectLater(
        ReadingSession.open(api, 'u', 'test', null, downloads: downloads(api)),
        throwsA(isA<ApiFailure>().having((e) => e.status, 'status', status)),
      );
    }
    final blocked = Downloads(shelf, fixture(), 'u', allowed: false);
    await expectLater(
      blocked.save(book, 10, (_) {}),
      throwsA(isA<ApiFailure>()),
    );
  });

  test(
    'a comic publishes one index row after all pages and cleans up partial writes',
    () async {
      files.fail = 'page-test-2';
      await expectLater(
        save(fixture(layout: 'comic')),
        throwsA(isA<StorageFailure>()),
      );
      expect(files.data, isEmpty);
      expect(await shelf.list(), isEmpty);
      files.fail = null;
      await save(fixture(layout: 'comic'));
      final copy = (await shelf.open('test'))!;
      expect(copy.data['pageWidth'], 720);
      expect((await shelf.list()).single.pages, 4);
      expect(await copy.image(3), isNotEmpty);
      expect(await shelf.remove(), 0);
      expect(files.data, isEmpty);
      await expectLater(
        save(fixture(layout: 'pdf-scan')),
        throwsA(isA<ApiFailure>()),
      );
      expect(files.data, isEmpty);
    },
  );

  test(
    'position order follows block and page order, retaining deliberate seeks',
    () {
      final data = <String, dynamic>{
        'place': encodePlace(at(5)),
        'manifest': {
          'blocks': [
            {'href': 'z', 'start': 0, 'end': 300},
            {'href': 'a', 'start': 0, 'end': 5},
            {'href': 'a', 'start': 5, 'end': 10},
          ],
        },
      };
      final copy = SavedCopy(data, files);
      expect(copy.expectedRevision(null), 0);
      expect(copy.expectedRevision(at(9)), 1);
      expect(copy.expectedRevision(at(6, revision: 2)), isNull);
      expect(copy.expectedRevision(at(300, href: 'z', revision: 2)), 2);
      data['pages'] = {
        'pages': [
          {'href': 'a'},
          {'href': 'z'},
        ],
      };
      expect(copy.expectedRevision(at(0, href: 'z', revision: 3)), isNull);
    },
  );

  test(
    'a stale replay cannot clear newer local progress or another reader’s position',
    () async {
      await save();
      await shelf.place('test', 'e', at(11), waiting: true);
      final other = fixture(
        intercept: (r) async => r.url.path.endsWith('/me')
            ? http.Response(
                '{"id":"other","name":"Other","role":"reader"}',
                200,
              )
            : null,
      );
      expect(await downloads(other).sendPlaces(), 0);
      expect((await shelf.open('test'))!.waiting, isTrue);
      final api = fixture(
        intercept: (r) async {
          if (r.method == 'PUT') {
            await shelf.place('test', 'e', at(35), waiting: true);
            return http.Response(
              jsonEncode(encodePlace(at(11, revision: 2))),
              200,
            );
          }
          return null;
        },
      );
      expect(await downloads(api).sendPlaces(), 1);
      expect((await shelf.open('test'))!.place, at(35));
      expect((await shelf.list()).single.waiting, isTrue);
    },
  );

  test(
    'A saved phone chapter is scoped to its owner and exact edition blocks',
    () async {
      final api = fixture();
      final edition = await Editions(api).prepare(book.id);
      final client = downloads(api);
      await client.keepCurrent(book, edition, at(9));
      final look = await ReadingSettings.open(
        book.id,
        read: (_) async => {'reader.way': 'read'},
      );
      final ready = await ReadyChapter.local(client, book, look);
      expect(ready?.offset, 9);
      expect(ready!.matches(book.id, edition, 'a'), isTrue);
      expect(ready.matches('another', edition, 'a'), isFalse);
      expect(ready.matches(book.id, edition, 'b'), isFalse);
      final manifest = edition.manifest!;
      final changed = Edition.fromJson(manifest, {
        ...manifest,
        'blocks': [
          for (final part in (manifest['blocks'] as List).cast<Json>())
            {...part, 'sha256': 'changed'},
        ],
      });
      expect(ready.matches(book.id, changed, 'a'), isFalse);
      expect(
        await ReadyChapter.local(
          Downloads(shelf, api, 'u', allowed: false),
          book,
          look,
        ),
        isNull,
      );
      store.data['notes.lastReader'] = 'another';
      expect(await ReadyChapter.local(client, book, look), isNull);
      api.close();
    },
  );

  test(
    'The open chapter survives a restart before prefetch completes',
    () async {
      final sample = StudioLibrary('missing');
      final fetching = Completer<void>();
      final allowNext = Completer<void>();
      var currentBlocks = 0, nextBlocks = 0, writes = 0, details = 0;
      final api = fixture(
        strict: false,
        intercept: (req) async {
          final path = req.url.path;
          if (path.endsWith('/block0')) currentBlocks++;
          if (path.endsWith('/detail')) details++;
          if (path.endsWith('/progress') && req.method == 'PUT') writes++;
          if (path.endsWith('/block1')) {
            nextBlocks++;
            if (!fetching.isCompleted) fetching.complete();
            await allowNext.future;
          }
          return sample.handle(req);
        },
      );
      addTearDown(api.close);
      final first = downloads(api);
      final r = await ReadingSession.open(
        api,
        'u',
        book.id,
        null,
        book: book,
        downloads: first,
      );
      final source = r.text;
      addTearDown(r.dispose);
      await fetching.future.timeout(const Duration(seconds: 3));
      final look = await ReadingSettings.open(
        book.id,
        read: (_) async => {'reader.way': 'focus'},
      );
      final restarted = Downloads(
        SavedBooks(store, files, owner),
        api,
        'u',
        allowed: true,
      );
      final cached = await ReadyChapter.local(restarted, book, look);
      expect(cached?.source, source);
      expect(cached?.offset, 0);
      expect(currentBlocks, 1);
      expect(details, 1);
      expect(writes, 0);
      allowNext.complete();
      await r.caching;
      first.dispose();
      final after = await ReadingSession.open(
        api,
        'u',
        book.id,
        null,
        book: book,
        downloads: restarted,
      );
      addTearDown(after.dispose);
      await after.caching;
      expect(after.text, source);
      await after.load(1, 0);
      expect(after.text, startsWith('The map room'));
      expect(currentBlocks, 1);
      expect(nextBlocks, 1);
      expect(writes, 0);
      final stored = (await shelf.open(book.id))!;
      expect(
        (stored.data['texts'] as Json).keys,
        unorderedEquals(['block0', 'block1']),
      );
      expect(stored.waiting, isFalse);
    },
  );

  test('A newer checkpoint wins a race with an older automatic copy', () async {
    final api = fixture();
    addTearDown(api.close);
    final edition = await Editions(api).prepare('test');
    final client = downloads(api);
    await client.keepCurrent(book, edition, at(8, revision: 5));
    await client.keepCurrent(book, edition, at(2, revision: 3));
    expect((await shelf.open('test'))!.place, at(8, revision: 5));
    await shelf.place(book.id, edition.id, at(10, revision: 5), waiting: true);
    await client.keepCurrent(book, edition, at(22, revision: 6));
    expect((await shelf.open('test'))!.place, at(10, revision: 5));
    expect((await shelf.open('test'))!.waiting, isTrue);
  });

  test(
    'A damaged cached block is fetched and repaired during a live open',
    () async {
      var reads = 0;
      final api = fixture(
        intercept: (req) async {
          if (req.url.path.endsWith('/blocks/b')) reads++;
          return null;
        },
      );
      addTearDown(api.close);
      final storage = downloads(api);
      final edition = await Editions(api).prepare('test');
      await storage.keepCurrent(book, edition, at(0, revision: 0));
      final before = reads;
      final broken = jsonDecode(files.data['book-test']!) as Json;
      (broken['texts'] as Json)['b'] = 'wrong text';
      files.data['book-test'] = jsonEncode(broken);
      final r = await ReadingSession.open(
        api,
        'u',
        book.id,
        null,
        book: book,
        downloads: storage,
      );
      addTearDown(r.dispose);
      await r.caching;
      expect(reads, before + 1);
      expect(r.text, isNot('wrong text'));
      expect((await shelf.open(book.id))!.text('b'), r.text);
    },
  );

  test(
    'automatic chapters yield to a manual download and survive a failed promotion',
    () async {
      final api = fixture();
      final edition = await Editions(api).prepare('test');
      await downloads(api).keepCurrent(book, edition, at(9));
      expect((await shelf.list()).single.automatic, isTrue);
      files.fail = 'book-test';
      await expectLater(save(), throwsA(isA<StorageFailure>()));
      expect((await shelf.open('test'))!.place, at(9));
      files.fail = null;
      await save();
      await downloads(api).keepCurrent(book, edition, at(10));
      expect((await shelf.list()).single.automatic, isFalse);
    },
  );
}
