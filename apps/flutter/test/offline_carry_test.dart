import 'dart:convert';

import 'package:crypto/crypto.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/edition.dart';
import 'package:wordperch_playground/data/offline/book_files.dart';
import 'package:wordperch_playground/data/offline/downloads.dart';
import 'package:wordperch_playground/data/offline/saved_books.dart';
import 'package:wordperch_playground/data/progress.dart';
import 'package:wordperch_playground/reader/reading_session.dart';

import 'queue_fixture.dart';

const _texts = {'a': 'The ferry left at dawn.', 'b': 'Nobody turned back.'};
const Json _entry = {'id': 'harbor', 'title': 'The Harbor', 'library': 'Sea'};
final _book = CatalogBook.fromJson(_entry);
const Checkpoint _carried = (
  href: 'b',
  offset: 0,
  revision: 1,
  device: null,
  at: null,
);
const Checkpoint _later = (
  href: 'b',
  offset: 7,
  revision: 2,
  device: null,
  at: null,
);

class _Files implements BookFiles {
  final contents = <String, String>{};
  @override
  Future<String?> read(String name) async => contents[name];
  @override
  Future<void> put(String name, String value) async => contents[name] = value;
  @override
  Future<void> remove(String name) async => contents.remove(name);
}

class _Phone {
  _Phone({this.place = _carried}) {
    store.data['notes.lastReader'] = 'ann';
  }
  Checkpoint? place;
  final store = MemoryStore();
  final files = _Files();
  bool connected = true;
  int asked = 0;

  late final manifest = {
    'editionId': 'new',
    'sourceSha256': 'source',
    'textVersion': 'wp-epub-text-1',
    'blocks': [
      for (final (spine, href) in _texts.keys.indexed)
        {
          'id': 'block-$href',
          'href': href,
          'spineIndex': spine,
          'start': 0,
          'end': _texts[href]!.length,
          'sha256': sha256.convert(utf8.encode(_texts[href]!)).toString(),
        },
    ],
  };
  Json get copy => {
    'editionId': 'new',
    'title': 'The Harbor',
    'sourceSha256': 'source',
    'textVersion': 'wp-epub-text-1',
    'placeNotice': 'another_edition',
  };

  late final api = Api(
    Uri.parse('https://example.test'),
    client: MockClient((request) async {
      asked++;
      if (!connected) throw http.ClientException('No connection');
      final path = request.url.path;
      http.Response json(Object value) => http.Response(
        jsonEncode(value),
        200,
        headers: {'content-type': 'application/json'},
      );
      if (path.endsWith('/prepare')) return json(copy);
      if (path.endsWith('/manifest')) return json(manifest);
      if (path.endsWith('/progress')) {
        final at = place;
        return at == null ? http.Response('', 204) : json(encodePlace(at));
      }
      if (path.endsWith('/markup')) {
        return json({
          'href': request.url.queryParameters['href'],
          'marks': <Json>[],
        });
      }
      for (final block in manifest['blocks'] as List<Json>) {
        if (path.endsWith('/${block['id']}')) {
          return json({'descriptor': block, 'text': _texts[block['href']]});
        }
      }
      if (path.endsWith('/notes')) return json({'notes': <Json>[]});
      return json(detail);
    }),
  );
  Json detail = {'book': _entry};
  late final books = SavedBooks(store, files, 'ann');
  late final downloads = Downloads(books, api, 'ann', allowed: true);

  Future<ReadingSession> away() async {
    connected = false;
    asked = 0;
    final session = await DeviceStorage({}).isolate(
      () => ReadingSession.open(
        api,
        'ann',
        'harbor',
        null,
        downloads: downloads,
        book: _book,
        offline: true,
      ),
    );
    addTearDown(session.dispose);
    expect(asked, 0, reason: 'nothing is asked of the server');
    return session;
  }

  Future<void> readOnline({Checkpoint? at, bool placed = false}) async =>
      downloads.keepCurrent(
        _book,
        await Editions(api).prepare('harbor'),
        at ?? _carried,
        source: _texts['b'],
        placed: placed,
      );
}

void main() {
  test(
    'a downloaded book says so with no connection until a place is kept',
    () async {
      final phone = _Phone();
      await phone.downloads.save(_book, 400, (_) {});
      final opened = await phone.away();
      expect(opened.edition.placeNotice, 'another_edition');
      expect((opened.href, opened.offset), ('b', 0));
      await phone.books.place('harbor', 'new', _later, waiting: true);
      final again = await phone.away();
      expect(again.edition.placeNotice, isNull);
      expect((again.href, again.offset), ('b', 7));
    },
  );

  test('a downloaded book without the chapter opens at the start', () async {
    final phone = _Phone(place: null);
    await phone.downloads.save(_book, 400, (_) {});
    final opened = await phone.away();
    expect(opened.edition.placeNotice, 'another_edition');
    expect((opened.href, opened.offset), ('a', 0));
    expect(opened.journal.revision, 0);
  });

  test('the copy kept while reading says so until a place is saved', () async {
    final phone = _Phone();
    await phone.readOnline();
    expect((await phone.away()).edition.placeNotice, 'another_edition');
    phone.connected = true;
    await phone.readOnline(at: _later, placed: true);
    expect((await phone.away()).edition.placeNotice, isNull);
  });

  test('a copy kept before it held the notice gains it when opened', () async {
    final phone = _Phone();
    await phone.readOnline(placed: true);
    expect((await phone.away()).edition.placeNotice, isNull);
    phone.connected = true;
    await phone.readOnline();
    expect((await phone.away()).edition.placeNotice, 'another_edition');
  });

  test('a copy saved by an older version still opens', () async {
    final phone = _Phone();
    await phone.books.keep({
      'bookId': 'harbor',
      'title': 'The Harbor',
      'editionId': 'new',
      'manifest': phone.manifest,
      'savedAt': 1,
      'place': encodePlace(_later),
      'texts': {for (final e in _texts.entries) 'block-${e.key}': e.value},
    });
    final opened = await phone.away();
    expect(opened.edition.placeNotice, isNull);
    expect((opened.href, opened.offset), ('b', 7));
  });

  test(
    'opening a saved book brings its chapter names and nothing else',
    () async {
      Json named(String title) => {
        'book': _entry,
        'sections': [
          {'href': 'a', 'chapter': null, 'title': title},
        ],
        'printedChapters': [
          {'href': 'a', 'offset': 0, 'title': title, 'number': null},
        ],
      };
      final phone = _Phone();
      await phone.downloads.save(_book, 400, (_) {});
      final edition = await Editions(phone.api).prepare('harbor');
      final before = (await phone.books.open('harbor'))!.data;
      final size = (await phone.books.list()).single.bytes;
      Future<Json> openWith(Json detail) async {
        phone.asked = 0;
        await phone.downloads.keepCurrent(
          _book,
          edition,
          _later,
          source: _texts['b'],
          details: Future.value(detail),
        );
        expect(phone.asked, 0, reason: 'no text is fetched');
        return (await phone.books.open('harbor'))!.data;
      }

      final after = await openWith(named('The Quay'));
      expect(after['detail'], named('The Quay'));
      expect({...after}..remove('detail'), {...before}..remove('detail'));
      expect((await phone.books.list()).single.bytes, greaterThan(size));

      final unread = await openWith({'book': _entry});
      expect(unread['detail'], named('The Quay'), reason: 'names are not lost');
      final lent = await openWith({
        ...named('Lent'),
        'book': {..._entry, 'loan': <String, Object>{}},
      });
      expect(lent['detail'], named('The Quay'));

      final offline = await phone.away();
      await offline.chapters.read();
      expect(offline.chapters.told!.single['title'], 'The Quay');
    },
  );

  test('the copy kept while reading takes new chapter names too', () async {
    final phone = _Phone();
    await phone.readOnline();
    phone.detail = {
      'book': _entry,
      'contents': [
        {'href': 'b', 'offset': 0, 'title': 'The Ferry', 'depth': 0},
      ],
    };
    await phone.downloads.keepCurrent(
      _book,
      await Editions(phone.api).prepare('harbor'),
      _carried,
      details: Future.value(phone.detail),
    );
    final copy = await phone.books.open('harbor');
    expect(copy!.data['detail'], phone.detail);
  });
}
