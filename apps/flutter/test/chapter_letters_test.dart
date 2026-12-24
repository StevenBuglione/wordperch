import 'dart:async';
import 'dart:convert';

import 'package:crypto/crypto.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/late_letters.dart';
import 'package:wordperch_playground/reader/reading_session.dart';

const _texts = {
  'a': 'The ferry left at dawn.',
  'b': 'Nobody turned back.',
  'c': 'The harbor was empty.',
};
const _slanted = 'assets/newsreader-italic.ttf';

http.Response _json(Object value) => http.Response(
  jsonEncode(value),
  200,
  headers: {'content-type': 'application/json'},
);

Api _server() {
  final blocks = [
    for (final (spine, href) in _texts.keys.indexed)
      {
        'id': 'block-$href',
        'href': href,
        'spineIndex': spine,
        'start': 0,
        'end': _texts[href]!.length,
        'sha256': sha256.convert(utf8.encode(_texts[href]!)).toString(),
      },
  ];
  final edition = {
    'editionId': 'new',
    'title': 'The Harbor',
    'sourceSha256': 'source',
    'textVersion': 'wp-epub-text-1',
  };
  return Api(
    Uri.parse('https://example.test'),
    client: MockClient((request) async {
      final path = request.url.path;
      if (path.endsWith('/prepare')) return _json(edition);
      if (path.endsWith('/manifest')) {
        return _json({...edition, 'blocks': blocks});
      }
      if (path.endsWith('/progress')) return http.Response('', 204);
      if (path.endsWith('/markup')) {
        final href = request.url.queryParameters['href'];
        return _json({
          'href': href,
          'marks': [
            if (href != 'b') {'kind': 'em', 'start': 4, 'end': 9},
          ],
        });
      }
      for (final block in blocks) {
        if (path.endsWith('/${block['id']}')) {
          return _json({'descriptor': block, 'text': _texts[block['href']]});
        }
      }
      if (path.endsWith('/notes')) return _json({'notes': <Json>[]});
      return http.Response('{}', 404);
    }),
  );
}

class _Shelf extends CachingAssetBundle {
  final italic = Completer<ByteData>();
  @override
  Future<ByteData> load(String key) => switch (key) {
    'FontManifest.json' => Future.value(
      ByteData.sublistView(utf8.encode('[]')),
    ),
    _slanted => italic.future,
    _ => Future.value(ByteData(1)),
  };
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  late _Shelf shelf;
  late List<String> added;
  late LateLetters letters;
  setUp(() {
    shelf = _Shelf();
    added = [];
    letters = LateLetters.here = LateLetters(
      bundle: shelf,
      moving: () => false,
      showing: () => false,
      add: (family, _) async => added.add(family),
      patience: const Duration(milliseconds: 50),
      pause: const Duration(milliseconds: 5),
    );
    addTearDown(() => LateLetters.here = null);
  });
  Future<ReadingSession> open({bool closes = true}) async {
    final session = await DeviceStorage(
      {},
    ).isolate(() => ReadingSession.open(_server(), 'ann', 'harbor', 'a'));
    if (closes) addTearDown(session.dispose);
    return session;
  }

  Future<void> styled(ReadingSession session) async {
    while (session.markup == null) {
      await Future<void>.delayed(const Duration(milliseconds: 2));
    }
  }

  test('a chapter is styled once its italics are there', () async {
    shelf.italic.complete(ByteData(1));
    final session = await open();
    session.addListener(() {
      if (session.markup != null) expect(added, contains('Newsreader'));
    });
    await styled(session);
    expect(added, ['Newsreader']);
  });

  test('italics that come late wait for the next chapter', () async {
    final session = await open();
    await styled(session);
    expect(added, isEmpty);
    shelf.italic.complete(ByteData(1));
    final done = letters.bring();
    await Future<void>.delayed(const Duration(milliseconds: 60));
    expect(added, isEmpty);
    await session.load(1, 0);
    await done;
    expect(added, contains('Newsreader'));
  });

  test('closing the book lets late italics in', () async {
    final session = await open(closes: false);
    await styled(session);
    shelf.italic.complete(ByteData(1));
    final done = letters.bring();
    await Future<void>.delayed(const Duration(milliseconds: 30));
    expect(added, isEmpty);
    session.dispose();
    await done;
    expect(added, contains('Newsreader'));
  });
}
