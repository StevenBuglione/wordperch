import 'dart:async';
import 'dart:convert';

import 'package:crypto/crypto.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/offline/saved_books.dart';

import '../queue_fixture.dart';
import 'two_readers.dart';

final _text = 'The boat came in late and nobody was on the quay. ' * 80;
const _chapters = ['a', 'b', 'c'];

class PlaceServer {
  int section = 0, offset = 0, revision = 1;
  String by = 'Phone';
  int saves = 0, asked = 0;
  bool away = false;
  Completer<void>? silence, unheard, unanswered;
  int began = 0;
  final _receipts = <String, Json>{};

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
    headers: {
      'content-type': 'application/json',
      'wordperch-reading-began': '$began',
    },
  );

  http.Response _progress(http.Request request) {
    if (request.method == 'GET') return _json(_place);
    final key = request.headers['idempotency-key']!;
    if (_receipts[key] case final saved?) return _json(saved);
    final known = int.tryParse(
      request.headers['wordperch-reading-began'] ?? '',
    );
    if ((known ?? began) < began ||
        request.headers['if-match'] != '"$revision"') {
      return _json({'code': 'checkpoint_changed', 'current': _place}, 412);
    }
    final sent = jsonDecode(request.body) as Json;
    section = _chapters.indexOf(sent['href'] as String);
    offset = sent['offset'] as int;
    by = 'Phone';
    revision++;
    saves++;
    if (request.headers['wordperch-new-reading'] == 'true') began = revision;
    return _json(_receipts[key] = _place);
  }

  Future<SavedBooks> kept() async {
    final store = MemoryStore()..data['notes.lastReader'] = 'ann';
    final books = SavedBooks(store, ShelfFiles(), 'ann');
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
      await silence?.future;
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
      if (path.endsWith('/manifest')) return _json(manifest);
      if (path.endsWith('/progress')) {
        if (request.method == 'GET') return _progress(request);
        await unheard?.future;
        final reply = _progress(request);
        await unanswered?.future;
        return reply;
      }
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
