import 'dart:async';
import 'dart:convert';

import 'package:crypto/crypto.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/offline/downloads.dart';
import 'package:wordperch_playground/data/offline/saved_books.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_session.dart';

import 'queue_fixture.dart';
import 'support/phone_tour.dart';
import 'support/two_readers.dart';

const _chapters = ['a', 'b', 'c'];
final _text = 'The boat came in late and nobody was on the quay. ' * 80;

typedef _At = (String, int, int);

Json _place(_At at) => {'href': at.$1, 'offset': at.$2, 'revision': at.$3};

http.Response _json(Object value, [int status = 200]) => http.Response(
  jsonEncode(value),
  status,
  headers: {'content-type': 'application/json'},
);

class _Server {
  _Server(this.place);
  _At? place;
  final saved = <(String, int)>[];
  bool away = false, refusesKey = false;

  http.Response progress(http.BaseRequest request) {
    if (request.method == 'GET') {
      return place == null ? http.Response('', 204) : _json(_place(place!));
    }
    final expected = [
      for (final header in request.headers.entries)
        if (header.key.toLowerCase() == 'if-match') header.value,
    ].join();
    if (expected.replaceAll('"', '') != '${place?.$3 ?? ''}') {
      return _json({
        'code': 'checkpoint_changed',
        if (place != null) 'current': _place(place!),
      }, 412);
    }
    final sent = jsonDecode((request as http.Request).body) as Json;
    place = (
      sent['href'] as String,
      sent['offset'] as int,
      (place?.$3 ?? 0) + 1,
    );
    saved.add((place!.$1, place!.$2));
    return _json(_place(place!));
  }

  late final api = Api(
    Uri.parse('https://books.example'),
    client: MockClient((request) async {
      if (away) throw http.ClientException('away');
      final path = request.url.path;
      if (path.endsWith('/me')) {
        return _json({
          'id': 'bob',
          'role': 'reader',
          'name': 'bob',
          'permissions': <String, bool>{},
        });
      }
      if (refusesKey) return _json({'code': 'upstream_key_rejected'}, 401);
      if (path.endsWith('/progress')) return progress(request);
      return _json({'id': 'harbor'});
    }),
  );
}

Json _manifest(String edition) => {
  'editionId': edition,
  'title': 'The Harbor',
  'sourceSha256': 'source',
  'textVersion': 'wp-epub-text-1',
  'blocks': [
    for (final (spine, href) in _chapters.indexed)
      {
        'id': 'block-$href',
        'href': href,
        'spineIndex': spine,
        'start': 0,
        'end': _text.length,
        'sha256': sha256.convert(utf8.encode(_text)).toString(),
      },
  ],
};

Future<SavedBooks> _inherited(
  MemoryStore store,
  _At left, {
  String reader = 'bob',
  String book = 'harbor',
  String edition = 'one',
  bool named = false,
}) async {
  store.data.addAll({'notes.lastReader': reader, 'saved.placesListed': '1'});
  final books = SavedBooks(store, ShelfFiles(), reader);
  await books.keep({
    'bookId': book,
    'title': 'The Harbor',
    'editionId': edition,
    'manifest': _manifest(edition),
    'savedAt': 1,
    'texts': {for (final href in _chapters) 'block-$href': _text},
    'place': _place(left),
    'placeUnsent': true,
  });
  if (!named) store.data['saved.reader'] = null;
  await books.connect();
  return books;
}

Future<bool> _waits(SavedBooks books) async =>
    (await books.list()).single.waiting;

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final revision in [3, 7]) {
    test('a further place of unknown origin waits when the server has one at '
        'revision $revision', () async {
      final server = _Server(('a', 40, revision));
      final books = await _inherited(MemoryStore(), ('b', 90, 3));
      final downloads = Downloads(books, server.api, 'bob', allowed: true);
      await downloads.reached();
      await downloads.reached();
      expect(server.place, ('a', 40, revision));
      expect(server.saved, isEmpty);
      expect(await _waits(books), isTrue);
      expect((await books.open('harbor'))?.place?.offset, 90);
    });
  }

  test('one that is not further on gives way to the server’s', () async {
    for (final server in [
      _Server(('c', 5, 3)),
      _Server(('b', 90, 3)),
      _Server(('b', 95, 8)),
    ]) {
      final before = server.place;
      final books = await _inherited(MemoryStore(), ('b', 90, 3));
      await Downloads(books, server.api, 'bob', allowed: true).reached();
      expect(server.place, before);
      expect(server.saved, isEmpty);
      expect(await _waits(books), isFalse);
    }
  });

  test('it is sent when the server has none', () async {
    final server = _Server(null);
    final books = await _inherited(MemoryStore(), ('b', 90, 3));
    await Downloads(books, server.api, 'bob', allowed: true).reached();
    expect(server.saved, [('b', 90)]);
    expect(await _waits(books), isFalse);
  });

  test('a place with its reader’s name beside it is still sent', () async {
    final server = _Server(('a', 40, 3));
    final books = await _inherited(MemoryStore(), ('b', 90, 3), named: true);
    await Downloads(books, server.api, 'bob', allowed: true).reached();
    expect(server.saved, [('b', 90)]);
  });

  testWidgets(
    'a kept book opens from the device while its library refuses the key',
    (tester) => DeviceStorage({}).isolate(() async {
      final server = _Server(null)..refusesKey = true;
      final books = await _inherited(MemoryStore(), ('b', 90, 3), named: true);
      final downloads = Downloads(books, server.api, 'bob', allowed: true);
      ReadingSession? opened;
      unawaited(
        ReadingSession.open(
          server.api,
          'bob',
          'harbor',
          null,
          downloads: downloads,
        ).then((r) => opened = r),
      );
      for (var i = 0; i < 50 && opened == null; i++) {
        await tester.pump(const Duration(milliseconds: 1));
      }
      expect((opened!.href, opened!.offset), ('b', 90));
      opened!
        ..seek(400)
        ..changed = true;
      expect(await opened!.save(), isTrue);
      expect(opened!.changed, isFalse);
      expect(await _waits(books), isTrue);
      expect((await books.open('harbor'))?.place?.offset, 400);
      opened!.dispose();
      await tester.pump(const Duration(seconds: 1));
    }),
  );

  testWidgets(
    'reading on from it without a network keeps it waiting',
    (tester) => DeviceStorage({}).isolate(() async {
      final server = _Server(('a', 40, 3))..away = true;
      final books = await _inherited(MemoryStore(), ('b', 90, 3));
      final downloads = Downloads(books, server.api, 'bob', allowed: true);
      ReadingSession? opened;
      unawaited(
        ReadingSession.open(
          server.api,
          'bob',
          'harbor',
          null,
          downloads: downloads,
          offline: true,
        ).then((r) => opened = r),
      );
      for (var i = 0; i < 50 && opened == null; i++) {
        await tester.pump(const Duration(milliseconds: 1));
      }
      final r = opened!;
      expect((r.href, r.offset), ('b', 90));
      Future<void> readTo(int offset) async {
        r
          ..seek(offset)
          ..changed = true;
        expect(await r.save(), isTrue);
        await tester.pump(const Duration(milliseconds: 10));
        expect(server.place, ('a', 40, 3));
        expect(await _waits(books), isTrue);
        expect((await books.open('harbor'))?.place?.offset, offset);
      }

      await readTo(400);
      server.away = false;
      await readTo(700);
      server.place = null;
      r
        ..seek(900)
        ..changed = true;
      await r.save();
      await tester.pump(const Duration(milliseconds: 10));
      expect(server.saved, [('b', 900)]);
      r
        ..seek(1000)
        ..changed = true;
      expect(await r.save(), isTrue);
      expect(server.saved.last, ('b', 1000));
      r.dispose();
      await tester.pump(const Duration(seconds: 1));
    }),
  );

  Future<void> asked(
    WidgetTester tester,
    Size screen,
    Future<void> Function(PhoneTour, _Server, SavedBooks) body,
  ) {
    final server = _Server(('a', 0, 3));
    return PhoneTour.run(
      tester,
      screen: screen,
      replies: {'editions/test/progress': server.progress},
      (tour) async {
        final session = tour.session;
        final books = await _inherited(
          MemoryStore(),
          ('c', 0, 3),
          book: 'test',
          edition: 'test',
        );
        session.downloads = Downloads(books, session.api, 'bob', allowed: true);
        await tour.show(
          ReadingPage(session, await session.catalog.book('test'), null),
        );
        await tour.settle(40);
        expect(find.text('Two places in this book'), findsOneWidget);
        expect(
          find.textContaining('that was never sent to your server'),
          findsOneWidget,
        );
        expect(server.saved, isEmpty);
        await body(tour, server, books);
      },
    );
  }

  for (final screen in const [Size(402, 874), Size(1440, 900)]) {
    testWidgets('Opening the book asks, and keeping this place at $screen '
        'leaves the server alone', (tester) async {
      await asked(tester, screen, (tour, server, books) async {
        await tester.tap(find.text('Keep this place'));
        await tour.settle(40);
        expect(server.place, ('a', 0, 3));
        expect(await _waits(books), isFalse);
      });
    });

    testWidgets('Choosing the further place at $screen saves it', (
      tester,
    ) async {
      await asked(tester, screen, (tour, server, books) async {
        await tester.tap(find.text('Keep the further place'));
        await tour.settle(40);
        expect(server.saved, [('c', 0)]);
        expect(await _waits(books), isFalse);
        expect(find.byType(ReadingPage), findsOneWidget);
      });
    });
  }
}
