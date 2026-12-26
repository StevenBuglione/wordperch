import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart' show SizedBox;
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/offline/kept_covers.dart';
import 'package:wordperch_playground/data/offline/kept_covers_host.dart';
import 'package:wordperch_playground/data/offline/storage.dart' show ownerKey;
import 'package:wordperch_playground/data/tv_covers.dart';
import 'package:wordperch_playground/data/tv_people.dart';
import 'package:wordperch_playground/reader/application.dart';

import 'support/tv_household.dart';

class _Server {
  final pictures = <String, String>{'one': 'first', 'two': 'second'};
  final closed = <String>{};
  final asked = <({String path, String? known})>[];
  final statuses = <int>[];
  bool reachable = true;
  Completer<void>? holds;

  String tag(String book) => '"${pictures[book].hashCode}-medium"';

  Future<http.Response> answer(http.Request request) async {
    if (!reachable) throw http.ClientException('gone');
    final known = request.headers['If-None-Match'];
    asked.add((path: '${request.url}', known: known));
    final book = request.url.pathSegments.firstWhere(pictures.containsKey);
    final reply = closed.contains(book)
        ? http.Response('{}', 404)
        : known == tag(book)
        ? http.Response('', 304, headers: {'etag': tag(book)})
        : http.Response(pictures[book]!, 200, headers: {'etag': tag(book)});
    statuses.add(reply.statusCode);
    await holds?.future;
    return reply;
  }

  Catalog get catalog => Catalog(
    Api(
      Uri.parse('https://books.example'),
      client: MockClient(answer),
      isDisplay: true,
    ),
  );
}

void main() {
  late Directory caches;
  late _Server server;
  setUp(() {
    caches = Directory.systemTemp.createTempSync('kept-covers');
    server = _Server();
  });
  tearDown(() => caches.deleteSync(recursive: true));

  CoverFolder folder([String owner = 'tv', int most = 1 << 20]) =>
      CoverFolder(owner, caches: Future.value(caches), most: most);
  int files() => caches.listSync(recursive: true).whereType<File>().length;

  Future<String?> start(String book, [String owner = 'tv']) async {
    final kept = folder(owner);
    final shown = await TvCovers(server.catalog, kept).cover(book);
    await kept.drop('nothing', 'medium');
    kept.close();
    return shown == null ? null : utf8.decode(shown);
  }

  test(
    'a cover comes back from the TV once the server says it stands',
    () async {
      expect(await start('one'), 'first');
      expect(await start('one'), 'first');
      expect(server.statuses, [200, 304]);
      expect(server.asked.first.known, isNull);
      expect(server.asked.last.known, server.tag('one'));
      expect(server.asked.last.path, contains('size=medium'));
    },
  );

  test('a changed cover is shown and replaces the kept one', () async {
    await start('one');
    server.pictures['one'] = 'redrawn';
    expect(await start('one'), 'redrawn');
    expect(await start('one'), 'redrawn');
    expect(server.statuses, [200, 200, 304]);
    expect(files(), 1);
  });

  test('a book closed to this TV shows nothing and leaves nothing', () async {
    await start('one');
    server.closed.add('one');
    expect(await start('one'), isNull);
    expect(files(), 0);
  });

  test('without an answer nothing is shown and the cover stays kept', () async {
    await start('one');
    server.reachable = false;
    await expectLater(start('one'), throwsA(isA<ApiFailure>()));
    server.reachable = true;
    expect(await start('one'), 'first');
    expect(server.statuses.last, 304);
  });

  test(
    'each person on a TV has their own covers, and one can be forgotten',
    () async {
      await start('one');
      await start('two');
      expect(await start('one', 'someone else'), 'first');
      expect(server.asked.last.known, isNull);
      expect(files(), 3);
      await forget(owner: 'tv', caches: Future.value(caches));
      expect(files(), 1);
      expect(await start('one', 'someone else'), 'first');
      expect(server.asked.last.known, isNotNull);
    },
  );

  test('a cover that comes after its reader left is kept for nobody', () async {
    final way = server.holds = Completer<void>();
    final alex = TvCovers(server.catalog, folder('alex'));
    final late = alex.cover('one');
    await pumpEventQueue();
    alex.close();
    final sam = folder('sam');
    expect(await sam.read('one', 'medium'), isNull);
    way.complete();
    await late;
    await sam.drop('nothing', 'medium');
    await pumpEventQueue();
    expect(files(), 0);
  });

  test('the covers unused for longest leave first', () async {
    KeptCover cover(String book) => (tag: '"$book"', bytes: Uint8List(400));
    final kept = folder('tv', 1300);
    for (final book in ['a', 'b', 'c']) {
      await kept.keep(book, 'medium', cover(book));
    }
    expect(await kept.read('a', 'medium'), isNotNull);
    await kept.keep('d', 'medium', cover('d'));
    expect(await kept.read('b', 'medium'), isNull);
    for (final book in ['a', 'c', 'd']) {
      expect((await kept.read(book, 'medium'))?.tag, '"$book"');
    }
    expect(files(), 3);
  });

  test('a damaged file is fetched again', () async {
    await start('one');
    final file = caches.listSync(recursive: true).whereType<File>().single;
    file.writeAsBytesSync(file.readAsBytesSync().sublist(0, 9));
    expect(await start('one'), 'first');
    expect(server.asked.last.known, isNull);
    expect(await start('one'), 'first');
    expect(server.statuses.last, 304);
  });

  test('small and medium covers are kept apart', () async {
    final kept = folder();
    await kept.keep('one', 'small', (tag: '"s"', bytes: Uint8List(3)));
    expect(await kept.read('one', 'medium'), isNull);
    expect((await kept.read('one', 'small'))?.tag, '"s"');
  });

  testWidgets('covers stay on the TV while someone else is added', (
    tester,
  ) async {
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(
          const MethodChannel('plugins.flutter.io/path_provider'),
          (call) async => caches.path,
        );
    final address = Uri.parse('https://books.example');
    final vault = Shelf()
      ..values['https://books.example#people'] = jsonEncode({
        'at': 0,
        'people': [
          const TvPerson(0, 'alex', 'Alex', device: 'tv', asks: false).saved,
        ],
        'owed': <int>[],
      });
    Api at(SessionCookies cookies) => Api(
      address,
      client: MockClient((request) async => http.Response('{}', 401)),
      isDisplay: true,
    );
    await tester.runAsync(() async {
      final kept = folder(ownerKey(address, 'alex', display: true));
      await kept.keep('one', 'medium', (tag: '"t"', bytes: Uint8List(3)));
      final people = TvPeople(vault, address, open: at, clear: () async {});
      await people.restore();
      await people.add();
      await tester.pumpWidget(
        ReaderApplication(at(people.cookies(people.place)), people: people),
      );
      await Future<void>.delayed(const Duration(milliseconds: 300));
      expect(files(), 1);
      await tester.pumpWidget(const SizedBox());
    });
  });

  testWidgets('a TV whose pairing ended keeps no cover', (tester) async {
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(
          const MethodChannel('plugins.flutter.io/path_provider'),
          (call) async => caches.path,
        );
    final address = Uri.parse('https://books.example');
    await tester.runAsync(() async {
      final kept = folder(ownerKey(address, 'tv', display: true));
      await kept.keep('one', 'medium', (tag: '"t"', bytes: Uint8List(3)));
    });
    expect(files(), 1);
    final api = Api(
      address,
      client: MockClient((request) async => http.Response('{}', 401)),
      isDisplay: true,
    );
    await tester.runAsync(() async {
      await tester.pumpWidget(ReaderApplication(api));
      await Future<void>.delayed(const Duration(milliseconds: 300));
    });
    await tester.pump();
    expect(files(), 0);
    await tester.pumpWidget(const SizedBox());
  });
}
