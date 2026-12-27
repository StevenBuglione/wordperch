import 'dart:convert';

import 'package:crypto/crypto.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/reader/again.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/reader/reading_spot.dart';

final _paragraph = 'The boat came in late and nobody was on the quay. ' * 6;
final _texts = {
  'a': List.filled(60, _paragraph).join('\n\n'),
  'b': 'The Quay\n\n${List.filled(30, _paragraph).join('\n\n')}',
};
final _stop = _texts['b']!.length ~/ 2;

class _Server {
  _Server({
    required this.away,
    this.status = 'reading',
    this.finishedAt,
    int? stopped,
  }) : stopped = stopped ?? _stop;
  final int stopped;
  final Duration away;
  final String status;
  final int? finishedAt;
  final saves = <Json>[];
  Json? elsewhere;

  late final Json entry = {
    'id': 'harbor',
    'title': 'The Harbor',
    'library': 'Sea',
    'status': status,
    'finishedAt': ?finishedAt,
  };
  CatalogBook get book => CatalogBook.fromJson(entry);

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

  late final api = Api(
    Uri.parse('https://example.test'),
    client: MockClient((request) async {
      http.Response json(Object value) => http.Response(
        jsonEncode(value),
        200,
        headers: {'content-type': 'application/json'},
      );
      final path = request.url.path;
      if (path.endsWith('/prepare')) {
        return json({
          'editionId': 'one',
          'title': 'The Harbor',
          'sourceSha256': 'source',
          'textVersion': 'wp-epub-text-1',
        });
      }
      if (path.endsWith('/manifest')) return json(manifest);
      if (path.endsWith('/progress')) {
        if (request.method == 'GET') {
          if (elsewhere case final place?) return json(place);
          return json({
            'href': 'b',
            'offset': stopped,
            'revision': 3,
            'savedAt':
                DateTime.now().subtract(away).millisecondsSinceEpoch ~/ 1000,
          });
        }
        final known = request.headers['If-Match'];
        if (elsewhere case final place?
            when known != '"${place['revision']}"') {
          return http.Response(
            jsonEncode({'code': 'checkpoint_changed', 'current': place}),
            412,
            headers: {'content-type': 'application/json'},
          );
        }
        final sent = jsonDecode(request.body) as Json;
        saves.add(sent);
        return json({
          'href': sent['href'],
          'offset': sent['offset'],
          'revision': 3 + saves.length,
        });
      }
      if (path.endsWith('/markup')) {
        return json({
          'href': request.url.queryParameters['href'],
          'marks': <Json>[],
        });
      }
      for (final block in manifest['blocks']! as List<Json>) {
        if (path.endsWith('/${block['id']}')) {
          return json({'descriptor': block, 'text': _texts[block['href']]});
        }
      }
      if (path.endsWith('/notes')) return json({'notes': <Json>[]});
      return json({'book': entry});
    }),
  );

  Future<ReadingSession> open([String? target]) async {
    final session = await DeviceStorage({}).isolate(
      () => ReadingSession.open(api, 'ann', 'harbor', target, book: book),
    );
    addTearDown(session.dispose);
    return session;
  }
}

const _days = Duration(days: 5);

void main() {
  test('after a few days a book opens at an earlier paragraph', () async {
    final r = await _Server(away: _days).open();
    expect(r.stopped.lookingBack, isTrue);
    expect(r.section, 1);
    expect(r.offset, lessThan(_stop));
    expect(r.offset, greaterThan(_stop - 900));
    expect(r.text.substring(0, r.offset), endsWith('\n\n'));
    expect(r.stopped.place, (chapter: 1, offset: _stop));
  });

  test('after one night it opens where the reader stopped', () async {
    final r = await _Server(away: const Duration(hours: 14)).open();
    expect(r.stopped.lookingBack, isFalse);
    expect(r.offset, _stop);
  });

  test(
    'a finished book, a reread and a chosen place open just there',
    () async {
      final done = await _Server(away: _days, status: 'finished').open();
      expect((done.stopped.lookingBack, done.offset), (false, _stop));
      final reread = await _Server(away: _days, finishedAt: 1700000000).open();
      expect((reread.stopped.lookingBack, reread.offset), (false, _stop));
      final chosen = await _Server(away: _days).open('b#12');
      expect((chosen.stopped.lookingBack, chosen.offset), (false, 12));
    },
  );

  test('nothing is saved until the reader is past the old place', () async {
    final server = _Server(away: _days);
    final r = await server.open();
    expect(await r.save(), isTrue);
    r.seek(r.offset + 20);
    expect(await r.save(), isTrue);
    await r.load(0, 40);
    expect(await r.save(), isTrue);
    expect(server.saves, isEmpty);
    await r.load(1, _stop + 400);
    expect(r.stopped.lookingBack, isFalse);
    expect(await r.save(), isTrue);
    expect(server.saves.single['offset'], _stop + 400);
  });

  test('having been past it once is enough', () async {
    final server = _Server(away: _days);
    final r = await server.open();
    r.seek(_stop + 400);
    r.seek(_stop - 200);
    await r.save();
    expect(server.saves.single['offset'], _stop - 200);
  });

  test('Home keeps the old place after a look back', () async {
    final server = _Server(away: _days);
    final r = await server.open();
    r.playback.mobilePace = true;
    expect(ReadingSpot.saved(server.book, r).chapter, isNull);
    r.sections = [
      for (final (i, href) in r.edition.chapters.indexed)
        {'href': href, 'chapter': i + 1},
    ];
    final spot = ReadingSpot.saved(server.book, r);
    expect(spot.chapter, 2);
    expect(spot.ready!.offset, _stop);
    await r.load(0, 40);
    final elsewhere = ReadingSpot.saved(server.book, r);
    expect(elsewhere.chapter, 2);
    expect(elsewhere.percent, spot.percent);
    expect(elsewhere.ready, isNull);
  });

  test('a place further on is offered, and taken only when asked', () async {
    final server = _Server(away: const Duration(hours: 14));
    final r = await server.open();
    await r.stopped.lookElsewhere();
    expect(r.stopped.further, isNull);
    server.elsewhere = {'href': 'b', 'offset': _stop + 2000, 'revision': 7};
    await r.stopped.lookElsewhere();
    expect(r.stopped.further?.offset, _stop + 2000);
    expect(r.offset, _stop);
    await r.stopped.goFurther();
    expect(r.offset, _stop + 2000);
    expect(r.stopped.further, isNull);
    r.seek(_stop + 2100);
    expect(await r.save(), isTrue);
    expect(server.saves.single['offset'], _stop + 2100);
  });

  test('an earlier place elsewhere is not offered', () async {
    final server = _Server(away: const Duration(hours: 14));
    final r = await server.open();
    server.elsewhere = {'href': 'a', 'offset': 10, 'revision': 7};
    await r.stopped.lookElsewhere();
    expect(r.stopped.further, isNull);
  });

  test('reading past the place found elsewhere takes the offer away', () async {
    final server = _Server(away: const Duration(hours: 14));
    final r = await server.open();
    server.elsewhere = {'href': 'b', 'offset': _stop + 2000, 'revision': 7};
    await r.stopped.lookElsewhere();
    r.seek(_stop + 1900);
    expect(r.stopped.further, isNull);
  });

  Json begun() => {'href': 'a', 'offset': 40, 'revision': 5, 'savedAt': 1};

  test('a device left at the end offers the new reading', () async {
    final server = _Server(away: Duration.zero, stopped: _texts['b']!.length);
    final r = await server.open();
    server.elsewhere = begun();
    r.seek(_stop);
    r.changed = true;
    expect(await r.save(), isFalse);
    expect(server.saves, isEmpty);
    expect(r.stopped.further?.href, 'a');
    r.seek(_stop + 300);
    expect(r.stopped.further, isNotNull);
    await r.stopped.goFurther();
    expect((r.section, r.offset), (0, 40));
    expect(r.stopped.further, isNull);
  });

  test('a device in the middle still saves over one that is behind', () async {
    final server = _Server(away: Duration.zero);
    final r = await server.open();
    server.elsewhere = begun();
    r.seek(_stop + 300);
    r.changed = true;
    expect(await r.save(), isTrue);
    expect(server.saves.single['href'], 'b');
  });

  test('a new reading is saved at the beginning', () async {
    final server = _Server(away: Duration.zero, stopped: _texts['b']!.length);
    final r = await server.open();
    await toTheBeginning(r);
    expect(server.saves.single, containsPair('href', 'a'));
    expect(server.saves.single, containsPair('offset', 0));
    expect(r.stopped.startedAgain, isFalse);
  });
}
