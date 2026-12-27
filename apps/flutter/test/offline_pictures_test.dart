import 'dart:convert';

import 'package:crypto/crypto.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/edition.dart';
import 'package:wordperch_playground/data/network.dart';
import 'package:wordperch_playground/data/offline/book_files.dart';
import 'package:wordperch_playground/data/offline/downloads.dart';
import 'package:wordperch_playground/data/offline/saved_books.dart';
import 'package:wordperch_playground/data/offline/saved_copy.dart';

import 'queue_fixture.dart';

const _texts = {'a': 'The ferry left.', 'b': 'Nobody turned.', 'c': 'Home.'};
const Json _entry = {'id': 'harbor', 'title': 'The Harbor', 'library': 'Sea'};
final _book = CatalogBook.fromJson(_entry);

class _Files implements BookFiles {
  final contents = <String, String>{};
  Iterable<String> get pictures =>
      contents.keys.where((name) => name.startsWith('page-'));
  @override
  Future<String?> read(String name) async => contents[fileName(name)];
  @override
  Future<void> put(String name, String value) async =>
      contents[fileName(name)] = value;
  @override
  Future<void> remove(String name) async => contents.remove(fileName(name));
}

class _TurnStore extends MemoryStore {
  Future<void> _last = Future.value();
  @override
  Future<void> sendInTurn(String kind, Future<void> Function() work) =>
      _last = _last.then((_) => work());
}

class _Net implements Network {
  bool free = false;
  void Function()? changed;
  @override
  Future<bool> unmetered() async => free;
  @override
  void Function() listen(void Function() changed) {
    this.changed = changed;
    return () => this.changed = null;
  }
}

class _Phone {
  _Phone({this.allowed = true}) {
    store.data['notes.lastReader'] = 'ann';
  }
  final bool allowed;
  bool closed = false, dropped = false;
  String? jacket = 'jacket';
  final store = _TurnStore();
  final files = _Files();
  final net = _Net();
  final asked = <String>[], widths = <String?>{};
  final pictures = <String, Object>{'cover.jpg': 'cover', 'map.png': 'map'};
  final drawn = <String, List<String>>{
    'a': ['cover.jpg'],
    'b': ['map.png', 'cover.jpg'],
  };
  final manifest = {
    'editionId': 'new',
    'sourceSha256': 'source',
    'textVersion': 'wp-epub-text-1',
    'blocks': [
      for (final (spine, MapEntry(key: href, value: text))
          in _texts.entries.indexed)
        {
          'id': 'block-$href',
          'href': href,
          'spineIndex': spine,
          'start': 0,
          'end': text.length,
          'sha256': sha256.convert(utf8.encode(text)).toString(),
        },
    ],
  };

  List<Json> marks(String href) => [
    for (final path in drawn[href] ?? const <String>[])
      {'start': 0, 'end': 0, 'kind': 'figure', 'image': path, 'alt': ''},
  ];

  http.Response _answer(http.Request request) {
    final path = request.url.path, query = request.url.queryParameters;
    asked.add(path.split('/').last);
    http.Response refused(int status, String code) => http.Response(
      jsonEncode({'code': code}),
      status,
      headers: {'content-type': 'application/json'},
    );
    http.Response json(Object value) => http.Response(
      jsonEncode(value),
      200,
      headers: {'content-type': 'application/json'},
    );
    if (path.endsWith('/prepare')) {
      dropped = false;
      return json({
        'editionId': 'new',
        'title': 'The Harbor',
        'sourceSha256': 'source',
        'textVersion': 'wp-epub-text-1',
      });
    }
    if (path.endsWith('/manifest')) return json(manifest);
    if (path.endsWith('/progress')) return http.Response('', 204);
    if (path.endsWith('/cover')) {
      return jacket == null
          ? refused(404, 'cover_not_found')
          : http.Response(jacket!, 200);
    }
    if (closed && path.contains('/editions/')) {
      return refused(404, 'reading_not_found');
    }
    if (dropped && (path.endsWith('/markup') || path.endsWith('/image'))) {
      return refused(409, 'edition_requires_prepare');
    }
    if (path.endsWith('/markup')) {
      return json({'href': query['href'], 'marks': marks(query['href']!)});
    }
    if (path.endsWith('/image')) {
      widths.add(query['width']);
      return switch (pictures[query['path']]) {
        final String body => http.Response(body, 200),
        final int status => http.Response('{}', status),
        _ => refused(404, 'image_not_found'),
      };
    }
    for (final block in manifest['blocks'] as List<Json>) {
      if (path.endsWith('/${block['id']}')) {
        return json({'descriptor': block, 'text': _texts[block['href']]});
      }
    }
    return json({'book': _entry});
  }

  late final api = Api(
    Uri.parse('https://example.test'),
    client: MockClient((request) async => _answer(request)),
  );
  late final books = SavedBooks(store, files, 'ann');
  late final downloads = Downloads(
    books,
    api,
    'ann',
    allowed: allowed,
    network: net,
  );
  Future<SavedEntry> get entry async => (await books.list()).single;

  Future<String?> shown(String path) async {
    final bytes = await (await books.open('harbor'))!.picture(path);
    return bytes == null ? null : utf8.decode(bytes);
  }

  Future<String?> get jacketKept async {
    final bytes = await books.cover('harbor');
    return bytes == null ? null : utf8.decode(bytes);
  }

  Future<void> savedBefore({Map<String, List<Json>> markup = const {}}) async {
    final data = {
      'bookId': 'harbor',
      'title': 'The Harbor',
      'editionId': 'new',
      'manifest': manifest,
      'savedAt': 1,
      'texts': {for (final e in _texts.entries) 'block-${e.key}': e.value},
      if (markup.isNotEmpty) 'markup': markup,
    };
    await files.put('book-harbor', jsonEncode(data));
    store.data['saved.placesListed'] = '1';
    store.data['saved.reader'] = 'ann';
    store.data['saved.books'] = jsonEncode([
      {
        'bookId': 'harbor',
        'title': 'The Harbor',
        'editionId': 'new',
        'savedAt': 1,
        'bytes': jsonEncode(data).length,
      },
    ]);
  }
}

void main() {
  test('a saved book has its pictures, at the size of the screen', () async {
    final phone = _Phone();
    final seen = <double>[];
    await phone.downloads.save(_book, 1000, seen.add);
    expect(await phone.shown('cover.jpg'), 'cover');
    expect(await phone.shown('map.png'), 'map');
    expect(phone.widths, {'1080'});
    expect(phone.asked.where((name) => name == 'image'), hasLength(2));
    expect(seen.last, 1);
    expect(seen, orderedEquals([...seen]..sort()));
  });

  test('a saved book has its cover without a server', () async {
    final phone = _Phone();
    await phone.downloads.save(_book, 400, (_) {});
    expect(phone.asked.where((name) => name == 'cover'), hasLength(1));
    expect(await phone.jacketKept, 'jacket');
    await phone.books.remove('harbor');
    expect(await phone.jacketKept, isNull);
    expect(phone.files.contents, isEmpty);
  });

  test('a book saved before gets its cover on Wi-Fi', () async {
    final phone = _Phone();
    await phone.savedBefore();
    expect(await phone.jacketKept, isNull);
    await phone.downloads.fillPictures(400);
    expect(await phone.jacketKept, isNull, reason: 'not on mobile data');
    phone.net.free = true;
    await phone.downloads.fillPictures(400);
    expect(await phone.jacketKept, 'jacket');
  });

  test('a book without a cover is not asked for one again', () async {
    final phone = _Phone()..jacket = null;
    await phone.downloads.save(_book, 400, (_) {});
    expect(await phone.jacketKept, isNull);
    expect((await phone.entry).lacksPictures, isFalse);
  });

  test('the size of a saved book counts its pictures', () async {
    final plain = _Phone()..drawn.clear();
    await plain.downloads.save(_book, 400, (_) {});
    final phone = _Phone();
    await phone.downloads.save(_book, 400, (_) {});
    final stored = phone.files.contents.values.fold(0, (n, v) => n + v.length);
    expect((await phone.entry).bytes, stored);
    expect((await phone.entry).bytes, greaterThan((await plain.entry).bytes));
  });

  test('removing a saved book removes its pictures', () async {
    final phone = _Phone();
    await phone.downloads.save(_book, 400, (_) {});
    expect(phone.files.pictures, hasLength(3));
    await phone.books.remove('harbor');
    expect(phone.files.contents, isEmpty);
  });

  test('a picture that fails leaves the book saved and is tried again on '
      'Wi-Fi', () async {
    final phone = _Phone()..pictures['map.png'] = 503;
    await phone.downloads.save(_book, 400, (_) {});
    expect(await phone.shown('cover.jpg'), 'cover');
    expect((await phone.entry).missing, ['map.png']);
    phone.pictures['map.png'] = 'map';
    await phone.downloads.fillPictures(400);
    expect(await phone.shown('map.png'), isNull, reason: 'not on mobile data');
    phone.net.free = true;
    await phone.downloads.fillPictures(400);
    expect(await phone.shown('map.png'), 'map');
    expect((await phone.entry).lacksPictures, isFalse);
  });

  test('a picture the book does not hold is not asked for again', () async {
    final phone = _Phone()..pictures.remove('map.png');
    await phone.downloads.save(_book, 400, (_) {});
    expect((await phone.entry).lacksPictures, isFalse);
    phone.asked.clear();
    phone.net.free = true;
    await phone.downloads.fillPictures(400);
    expect(phone.asked, isEmpty);
  });

  test('a book saved before gets its pictures on Wi-Fi and keeps its text and '
      'place', () async {
    final phone = _Phone();
    await phone.savedBefore();
    await phone.books.place('harbor', 'new', (
      href: 'b',
      offset: 3,
      revision: 4,
      device: null,
      at: null,
    ), waiting: true);
    final before = (await phone.books.open('harbor'))!.data;
    phone.downloads.watchPictures(() => 400);
    await pumpEventQueue();
    expect(phone.asked, isEmpty);
    phone.net.free = true;
    phone.net.changed!();
    await pumpEventQueue(times: 200);
    expect(await phone.shown('cover.jpg'), 'cover');
    expect(await phone.shown('map.png'), 'map');
    final after = (await phone.books.open('harbor'))!.data;
    expect({...after}..remove('markup'), before);
    expect((await phone.entry).waiting, isTrue);
    expect(phone.asked.toSet(), {'markup', 'image', 'cover'});
    phone.asked.clear();
    phone.net.changed!();
    await pumpEventQueue();
    expect(phone.asked, isEmpty);
    phone.downloads.dispose();
    expect(phone.net.changed, isNull);
  });

  test('a reader who may no longer save books gets no pictures', () async {
    final phone = _Phone(allowed: false);
    await phone.savedBefore();
    phone.net.free = true;
    await phone.downloads.fillPictures(400);
    expect(phone.asked, isEmpty);
    final refused = _Phone()..pictures.updateAll((_, _) => 403);
    await refused.savedBefore();
    refused.net.free = true;
    await refused.downloads.fillPictures(400);
    expect(refused.files.pictures, isEmpty);
    expect(refused.asked.where((name) => name == 'image'), hasLength(1));
  });

  test('a book out of reach for a while gets its pictures later', () async {
    final phone = _Phone()..closed = true;
    await phone.savedBefore();
    phone.net.free = true;
    await phone.downloads.fillPictures(400);
    expect((await phone.entry).lacksPictures, isTrue);
    phone
      ..closed = false
      ..dropped = true;
    await phone.downloads.fillPictures(400);
    expect(await phone.shown('cover.jpg'), 'cover');
    expect(await phone.shown('map.png'), 'map');
    expect(phone.asked.where((name) => name == 'prepare'), hasLength(1));
  });

  test('a removed book is not brought back by a picture on its way', () async {
    final phone = _Phone();
    await phone.savedBefore();
    final entry = await phone.books.listPictures('harbor', 'new', {
      'a': phone.marks('a'),
    });
    expect(entry!.missing, ['cover.jpg', coverPath]);
    await phone.books.remove('harbor');
    expect(
      await phone.books.keepPicture('harbor', 'new', 'cover.jpg', 'late'),
      isNull,
    );
    expect(phone.files.contents, isEmpty);
  });

  test('the chapters kept while reading carry their pictures along', () async {
    final phone = _Phone()..drawn['c'] = ['end.png'];
    phone.pictures['end.png'] = 'end';
    phone.net.free = true;
    phone.downloads.watchPictures(() => 400);
    final edition = await Editions(phone.api).prepare('harbor');
    Future<void> read(String href) async {
      await phone.downloads.keepCurrent(_book, edition, (
        href: href,
        offset: 0,
        revision: 1,
        device: null,
        at: null,
      ));
      await pumpEventQueue(times: 200);
    }

    await read('a');
    expect(phone.files.pictures, hasLength(3));
    phone.asked.clear();
    await read('b');
    expect(await phone.shown('map.png'), 'map');
    expect(await phone.shown('end.png'), 'end');
    expect(phone.asked.where((name) => name == 'image'), hasLength(1));
    await read('c');
    expect(phone.files.pictures, hasLength(2));
  });
}
