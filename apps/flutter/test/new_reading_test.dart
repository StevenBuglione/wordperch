import 'dart:convert';

import 'package:crypto/crypto.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/offline/book_files.dart';
import 'package:wordperch_playground/data/offline/downloads.dart';
import 'package:wordperch_playground/data/offline/saved_books.dart';
import 'package:wordperch_playground/data/waiting_places.dart';
import 'package:wordperch_playground/reader/again.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/reader/two_places.dart';
import 'package:wordperch_playground/reader/unsent_place.dart';

import 'queue_fixture.dart';

const _w = ReaderStrings('en');
final _texts = {
  for (final name in ['a', 'b', 'c'])
    name: List.filled(80, 'The boat $name came in late that night. ').join(),
};
const Json _entry = {'id': 'harbor', 'title': 'The Harbor', 'library': 'Sea'};
final _book = CatalogBook.fromJson(_entry);

class _Server {
  _Server({this.began = 0});
  int? began;
  ({String href, int offset, int revision})? place = (
    href: 'b',
    offset: 40,
    revision: 1,
  );
  (String, int)? get at => place == null ? null : (place!.href, place!.offset);

  void startOver() {
    began = place!.revision + 1;
    place = null;
  }

  late final manifest = {
    'editionId': 'one',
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

  http.Response _json(Object value, [int status = 200]) => http.Response(
    jsonEncode(value),
    status,
    headers: {
      'content-type': 'application/json',
      if (began case final began?) 'wordperch-reading-began': '$began',
    },
  );

  Json? get _place => place == null
      ? null
      : {
          'href': place!.href,
          'offset': place!.offset,
          'revision': place!.revision,
        };

  http.Response _save(http.Request request) {
    final display = request.url.path.contains('/display/');
    final sent = jsonDecode(request.body) as Json;
    final known = int.tryParse(
      request.headers['WordPerch-Reading-Began'] ?? '',
    );
    final expected = display
        ? sent['expectedRevision'] as int? ?? 0
        : int.parse(request.headers['If-Match']?.replaceAll('"', '') ?? '0');
    final over = began != null && known != null && known < began!;
    if (over || expected != (place?.revision ?? 0)) {
      return display
          ? _json({
              'saved': false,
              'checkpoint': _place ?? {'href': 'a', 'offset': 0, 'revision': 0},
            })
          : _json({'code': 'checkpoint_changed', 'current': ?_place}, 412);
    }
    final next = place == null
        ? ((began ?? 0) > 0 ? began! : 1)
        : place!.revision + 1;
    place = (
      href: sent['href'] as String,
      offset: sent['offset'] as int,
      revision: next,
    );
    if (began != null && request.headers['WordPerch-New-Reading'] == 'true') {
      began = next;
    }
    return _json(display ? {'saved': true, 'checkpoint': _place} : _place!);
  }

  Json _section(String href) => {
    'href': href,
    'text': _texts[href],
    'sha256': sha256.convert(utf8.encode(_texts[href]!)).toString(),
  };

  http.Response answer(http.Request request) {
    final path = request.url.path;
    if (path.endsWith('/me')) {
      return _json({
        'id': 'ann',
        'role': 'reader',
        'name': 'Ann',
        'permissions': <String, bool>{},
      });
    }
    if (path.endsWith('/prepare')) {
      return _json({
        'editionId': 'one',
        'title': 'The Harbor',
        'sourceSha256': 'source',
        'textVersion': 'wp-epub-text-1',
      });
    }
    if (path.endsWith('/open')) {
      return _json({
        ..._section(place?.href ?? 'a'),
        'editionId': 'one',
        'title': 'The Harbor',
        'sections': [
          for (final MapEntry(key: href, value: text) in _texts.entries)
            {'href': href, 'length': text.length},
        ],
      });
    }
    if (path.endsWith('/section')) {
      return _json(_section(request.url.queryParameters['href']!));
    }
    if (path.endsWith('/manifest')) return _json(manifest);
    if (path.endsWith('/progress')) {
      if (request.method == 'PUT') return _save(request);
      return place == null
          ? http.Response(
              '',
              204,
              headers: {
                if (began case final began?)
                  'wordperch-reading-began': '$began',
              },
            )
          : _json(_place!);
    }
    if (path.endsWith('/markup')) {
      return _json({
        'href': request.url.queryParameters['href'],
        'marks': <Json>[],
      });
    }
    for (final block in manifest['blocks']! as List<Json>) {
      if (path.endsWith('/${block['id']}')) {
        return _json({'descriptor': block, 'text': _texts[block['href']]});
      }
    }
    if (path.endsWith('/notes')) return _json({'notes': <Json>[]});
    return _json({'book': _entry});
  }
}

class _Files implements BookFiles {
  final contents = <String, String>{};
  @override
  Future<String?> read(String name) async => contents[name];
  @override
  Future<void> put(String name, String value) async => contents[name] = value;
  @override
  Future<void> remove(String name) async => contents.remove(name);
}

class _Device {
  _Device(this.server, {this.tv = false}) {
    store.data['notes.lastReader'] = 'ann';
  }
  final _Server server;
  final bool tv;
  final store = MemoryStore(), settings = DeviceStorage({});
  bool away = false, deaf = false;
  late final api = Api(
    Uri.parse('https://example.test'),
    isDisplay: tv,
    client: MockClient((request) async {
      if (away) throw http.ClientException('away');
      final reply = server.answer(request);
      if (deaf && request.method == 'PUT') throw http.ClientException('lost');
      return reply;
    }),
  );
  late final books = SavedBooks(store, _Files(), 'ann');
  late final downloads = Downloads(books, api, 'ann', allowed: true);
  late final waiting = settings.isolate(() => WaitingPlaces(api, 'ann'));

  Future<ReadingSession> open() async {
    final session = await settings.isolate(
      () => ReadingSession.open(
        api,
        'ann',
        'harbor',
        null,
        book: _book,
        downloads: tv ? null : downloads,
        waiting: tv ? waiting : null,
        offline: away && !tv,
      ),
    );
    addTearDown(session.dispose);
    return session;
  }

  Future<bool> turn(ReadingSession r, int section, int offset) async {
    await r.load(section, offset);
    r.changed = true;
    return r.save();
  }

  Future<void> readAway(int section, int offset) async {
    await downloads.save(_book, 400, (_) {});
    away = true;
    final r = await open();
    expect(await turn(r, section, offset), isTrue);
    away = false;
  }
}

void main() {
  test('a page turned in the earlier reading leaves the new one alone, and the '
      'new place is offered', () async {
    final server = _Server();
    final left = await _Device(server).open();
    final other = _Device(server);
    await toTheBeginning(await other.open());
    expect((server.at, server.began), (('a', 0), 2));

    expect(await _Device(server).turn(left, 2, 10), isFalse);
    expect(server.at, ('a', 0));
    expect(
      (left.stopped.further?.href, left.stopped.further?.offset),
      ('a', 0),
    );
    await left.stopped.goFurther();
    expect((left.href, left.offset, left.journal.begun), ('a', 0, false));
    expect(await _Device(server).turn(left, 0, 50), isTrue);
    expect((server.at, server.began), (('a', 50), 2));
  });

  test('staying here takes the place into the new reading', () async {
    final server = _Server();
    final device = _Device(server), left = await device.open();
    await toTheBeginning(await _Device(server).open());
    expect(await device.turn(left, 2, 10), isFalse);
    left.journal.acceptRevision();
    expect(await left.save(), isTrue);
    expect((server.at, server.began), (('c', 10), 2));
  });

  test('Start over is a new reading without a place yet', () async {
    final server = _Server();
    final device = _Device(server), left = await device.open();
    server.startOver();
    expect(await device.turn(left, 2, 10), isFalse);
    expect(server.at, isNull);
    expect(
      (left.stopped.further?.href, left.stopped.further?.offset),
      ('a', 0),
    );
    await left.stopped.goFurther();
    expect(await device.turn(left, 0, 30), isTrue);
    expect((server.at, server.place!.revision), (('a', 30), 2));
  });

  test('a place read away in the earlier reading is not sent', () async {
    final server = _Server(), device = _Device(server);
    await device.readAway(2, 10);
    await toTheBeginning(await _Device(server).open());
    for (var look = 0; look < 2; look++) {
      expect(await device.downloads.sendPlaces(), 0);
      expect(server.at, ('a', 0));
    }
    expect((await device.books.open('harbor'))!.waiting, isTrue);
    expect(await device.downloads.remove(), 0);
    expect(await device.books.open('harbor'), isNull);
    expect((await device.downloads.left.of('harbor'))!.href, 'c');
  });

  test('without a new reading it is sent as always', () async {
    final server = _Server(), device = _Device(server);
    await device.readAway(2, 10);
    expect(await device.downloads.sendPlaces(), 1);
    expect(server.at, ('c', 10));
  });

  test('a copy from before the app knew of readings waits as well', () async {
    final server = _Server(began: null), device = _Device(server);
    await device.readAway(2, 10);
    server
      ..place = (href: 'a', offset: 0, revision: 2)
      ..began = 2;
    expect(await device.downloads.sendPlaces(), 0);
    expect(server.at, ('a', 0));
  });

  test('a TV that was cut off keeps its earlier place to itself', () async {
    final server = _Server(), sofa = _Device(server, tv: true);
    final r = await sofa.open();
    await r.load(2, 10);
    r.changed = true;
    sofa.away = true;
    expect(await r.save(), isTrue);
    sofa.away = false;
    await toTheBeginning(await _Device(server).open());
    await sofa.waiting.send();
    expect(server.at, ('a', 0));
    expect((await sofa.waiting.of('harbor'))?.href, 'c');
    final next = await sofa.open();
    expect((next.href, next.offset), ('a', 0));
  });

  for (final page in [0, 60]) {
    test('a TV goes on in the new reading it began without an answer, '
        'from $page', () async {
      final server = _Server()..place = (href: 'c', offset: 90, revision: 1);
      final sofa = _Device(server, tv: true);
      final r = await sofa.open();
      sofa.deaf = true;
      await toTheBeginning(r);
      expect((server.at, server.began), (('a', 0), 2));
      if (page > 0) {
        r.seek(page);
        r.changed = true;
        expect(await r.save(), isTrue);
      }
      sofa.deaf = false;
      final next = await sofa.open();
      expect((next.href, next.offset), ('a', page));
      await sofa.waiting.send();
      expect((server.at, server.began), (('a', page), 2));
      expect(await sofa.waiting.of('harbor'), isNull);
    });
  }

  test('an older server keeps the last place, as before', () async {
    final server = _Server(began: null);
    final device = _Device(server), left = await device.open();
    await toTheBeginning(await _Device(server).open());
    expect(await device.turn(left, 2, 10), isTrue);
    expect(server.at, ('c', 10));
  });

  Future<BuildContext> page(WidgetTester tester) async {
    await tester.pumpWidget(
      const MaterialApp(home: Scaffold(body: SizedBox.expand())),
    );
    return tester.element(find.byType(SizedBox).first);
  }

  for (final (answer, place) in [
    (_w.placeBegunEarlier, ('c', 10)),
    (_w.placeBegunKeep, ('a', 0)),
  ]) {
    testWidgets('opening the book asks about the earlier place: $answer', (
      tester,
    ) async {
      final server = _Server(), device = _Device(server);
      await device.readAway(2, 10);
      await toTheBeginning(await _Device(server).open());
      await device.downloads.sendPlaces();
      final r = await device.open();
      expect((r.href, r.offset), ('a', 0));
      final settled = settleUnsentPlace(await page(tester), r, r.load);
      await tester.pumpAndSettle();
      expect(find.textContaining('was started again'), findsOneWidget);
      await tester.tap(find.text(answer));
      await tester.pumpAndSettle();
      await settled;
      expect(server.at, place);
      expect((await device.books.open('harbor'))!.waiting, isFalse);
    });
  }

  testWidgets('leaving the page asks in the same words', (tester) async {
    final server = _Server(), device = _Device(server);
    final r = await device.open();
    await toTheBeginning(await _Device(server).open());
    expect(await device.turn(r, 2, 10), isFalse);
    final context = await page(tester);
    final asked = askWhichPlace(context, r);
    await tester.pumpAndSettle();
    expect(find.textContaining('was started again'), findsOneWidget);
    await tester.tap(find.text(_w.placeBegunGo));
    await tester.pumpAndSettle();
    expect(await asked, WhichPlace.there);
  });
}
