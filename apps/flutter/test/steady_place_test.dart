import 'dart:async';
import 'dart:convert';

import 'package:crypto/crypto.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/offline/book_files.dart';
import 'package:wordperch_playground/data/offline/downloads.dart';
import 'package:wordperch_playground/data/offline/saved_books.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/reader/steady_place.dart';

import 'queue_fixture.dart';

final _text = 'The boat came in late and nobody was on the quay. ' * 80;
const _chapters = ['a', 'b', 'c'];

class _Files implements BookFiles {
  final contents = <String, String>{};
  @override
  Future<String?> read(String name) async => contents[name];
  @override
  Future<void> put(String name, String value) async => contents[name] = value;
  @override
  Future<void> remove(String name) async => contents.remove(name);
}

class _Server {
  int section = 0, offset = 0, revision = 1;
  String by = 'Phone';
  int saves = 0, asked = 0;
  bool away = false;

  void tv(int chapter, int at) {
    section = chapter;
    offset = at;
    by = 'Living Room TV';
    revision++;
  }

  Json get _place => {
    'href': _chapters[section],
    'offset': offset,
    'revision': revision,
    'savedBy': by,
    'savedAt': DateTime.now().millisecondsSinceEpoch ~/ 1000,
  };
  (String, int) get place => (_chapters[section], offset);

  late final manifest = {
    'editionId': 'one',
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

  http.Response _json(Object value, [int status = 200]) => http.Response(
    jsonEncode(value),
    status,
    headers: {'content-type': 'application/json'},
  );

  http.Response _progress(http.Request request) {
    if (request.method == 'GET') return _json(_place);
    if (request.headers['if-match'] != '"$revision"') {
      return _json({'code': 'checkpoint_changed', 'current': _place}, 412);
    }
    final sent = jsonDecode(request.body) as Json;
    section = _chapters.indexOf(sent['href'] as String);
    offset = sent['offset'] as int;
    by = 'Phone';
    revision++;
    saves++;
    return _json(_place);
  }

  Future<SavedBooks> kept() async {
    final store = MemoryStore()..data['notes.lastReader'] = 'ann';
    final books = SavedBooks(store, _Files(), 'ann');
    final saved = await books.keep({
      'bookId': 'harbor',
      'title': 'The Harbor',
      'editionId': 'one',
      'manifest': manifest,
      'savedAt': 1,
      'texts': {for (final href in _chapters) 'block-$href': _text},
    });
    expect(saved, isTrue);
    return books;
  }

  late final api = Api(
    Uri.parse('https://example.test'),
    client: MockClient((request) async {
      final path = request.url.path;
      asked++;
      if (away) throw http.ClientException('no network');
      if (path.endsWith('/prepare')) {
        return _json({
          'editionId': 'one',
          'title': 'The Harbor',
          'sourceSha256': 'source',
          'textVersion': 'wp-epub-text-1',
        });
      }
      if (path.endsWith('/manifest')) return _json(manifest);
      if (path.endsWith('/progress')) return _progress(request);
      if (path.endsWith('/markup')) {
        return _json({
          'href': request.url.queryParameters['href'],
          'marks': <Json>[],
        });
      }
      for (final block in manifest['blocks']! as List<Json>) {
        if (path.endsWith('/${block['id']}')) {
          return _json({'descriptor': block, 'text': _text});
        }
      }
      return _json({'notes': <Json>[]});
    }),
  );
}

void main() {
  void phone(
    String name,
    Future<void> Function(WidgetTester, _Server, ReadingSession) body, {
    bool downloaded = false,
  }) => testWidgets(
    name,
    (tester) => DeviceStorage({}).isolate(() async {
      final server = _Server();
      final books = downloaded ? await server.kept() : null;
      ReadingSession? opened;
      unawaited(
        ReadingSession.open(
          server.api,
          'ann',
          'harbor',
          null,
          downloads: books == null
              ? null
              : Downloads(books, server.api, 'ann', allowed: true),
        ).then((r) => opened = r),
      );
      for (var i = 0; i < 50 && opened == null; i++) {
        await tester.pump(const Duration(milliseconds: 1));
      }
      final r = opened!;
      await body(tester, server, r);
      r.dispose();
      await tester.pump(const Duration(seconds: 1));
    }),
  );

  Future<void> wait(WidgetTester tester, Duration time) async {
    await tester.pump(time);
    for (var i = 0; i < 10; i++) {
      await tester.pump(const Duration(milliseconds: 1));
    }
    for (var i = 0; i < 10; i++) {
      await tester.pump(const Duration(milliseconds: 1));
    }
  }

  phone('a page turned inside a chapter is saved while the book is open', (
    tester,
    server,
    r,
  ) async {
    r.seek(500);
    await wait(tester, SteadyPlace.rest);
    expect(server.place, ('a', 500));
    await wait(tester, SteadyPlace.often * 3);
    expect(server.saves, 1, reason: 'a book lying open is not saved again');
  });

  phone('a paused book asks the server for nothing', (tester, server, r) async {
    r.speaking.value = true;
    r.spoken(700);
    await wait(tester, SteadyPlace.often);
    r.speaking.value = false;
    await wait(tester, SteadyPlace.rest);
    expect((server.place, server.saves), (('a', 700), 1));
    final asked = server.asked;
    await wait(tester, SteadyPlace.often * 6);
    expect(server.asked, asked, reason: 'a minute of pause');
    r.spoken(700);
    r.seek(700);
    await wait(tester, SteadyPlace.often * 3);
    expect(server.asked, asked, reason: 'the place was named but never moved');
    r.seek(900);
    r.seek(700);
    await wait(tester, SteadyPlace.often * 3);
    expect(server.asked, asked, reason: 'looked ahead and came back');
    r.seek(701);
    await wait(tester, SteadyPlace.rest);
    expect((server.place, server.asked), (('a', 701), asked + 1));
  });

  phone('listening for a minute saves once every ten seconds', (
    tester,
    server,
    r,
  ) async {
    r.speaking.value = true;
    final asked = server.asked;
    for (var at = 1; at <= 60; at++) {
      r.spoken(at * 10);
      await tester.pump(const Duration(seconds: 1));
    }
    expect(server.saves, inInclusiveRange(5, 6));
    expect(server.asked - asked, server.saves, reason: 'and nothing beside it');
    r.speaking.value = false;
    await wait(tester, SteadyPlace.rest);
  });

  phone('a place read without a network arrives when the network is back', (
    tester,
    server,
    r,
  ) async {
    server.away = true;
    r.seek(500);
    await wait(tester, SteadyPlace.rest);
    await wait(tester, SteadyPlace.often);
    expect(server.saves, 0);
    server.away = false;
    await wait(tester, SteadyPlace.often);
    expect(server.place, ('a', 500));
    await wait(tester, SteadyPlace.often * 3);
    expect(server.saves, 1);
  }, downloaded: true);

  phone('a book read aloud is saved every few seconds', (
    tester,
    server,
    r,
  ) async {
    r.speaking.value = true;
    r.spoken(700);
    await wait(tester, SteadyPlace.rest);
    expect(server.saves, 0);
    await wait(tester, SteadyPlace.often);
    expect(server.place, ('a', 700));
    r.spoken(760);
    r.speaking.value = false;
    await wait(tester, SteadyPlace.rest);
    expect(server.place, ('a', 760), reason: 'stopping saves at once');
  });

  phone('a place another device left further back asks nothing', (
    tester,
    server,
    r,
  ) async {
    r.seek(2000);
    server.tv(0, 40);
    await wait(tester, SteadyPlace.rest);
    expect(server.place, ('a', 2000));
    expect(r.journal.conflicted, isFalse);
    expect(r.stopped.further, isNull);
  });

  phone('a place further on is offered and never written over', (
    tester,
    server,
    r,
  ) async {
    r.seek(500);
    server.tv(2, 900);
    await wait(tester, SteadyPlace.rest);
    expect(server.place, ('c', 900));
    expect(r.stopped.further?.device, 'Living Room TV');
    unawaited(r.stopped.goFurther());
    await wait(tester, const Duration(milliseconds: 1));
    expect((r.href, r.offset), ('c', 900));
    r.seek(1200);
    await wait(tester, SteadyPlace.rest);
    expect(server.place, ('c', 1200));
  });
}
