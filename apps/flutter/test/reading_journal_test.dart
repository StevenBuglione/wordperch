import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/models.g.dart' show Home;
import 'package:wordperch_playground/data/discovery.dart';
import 'package:wordperch_playground/data/progress.dart';
import 'package:wordperch_playground/data/reading_journal.dart';

void main() {
  final book = {
    'title': 'The Lantern',
    'library': 'Stories',
    'id': '1',
    'progressPercent': 0,
    'coverPath': 'cover',
  };
  test('the server moves the last book out of the reading row', () {
    final current = {...book, 'sectionHref': 'start', 'progressPercent': 0};
    final home = homeOf({
      'featured': current,
      'reading': [
        {...book, 'id': '2'},
      ],
      'books': [book],
    });
    expect(home.featured?.id, '1');
    expect(home.groups['also']!.single.books.map((b) => b.id), ['2']);
    expect(home.groups['recent'], isNull);
    final fresh = homeOf({
      'featured': book,
      'books': [book],
    });
    expect(fresh.featured?.id, '1');
    expect(fresh.askBook, isNull);
    expect(fresh.groups['recent'], isNull);
    final finished = homeOf({
      'featured': {...book, 'progressPercent': 100},
      'reading': [
        {...book, 'id': '2', 'progressPercent': 12},
      ],
    });
    expect(finished.featured?.id, '1');
    expect(finished.askBook?.id, '2');
  });
  test('server dwell counts words, long runs and blank ranges', () {
    expect(readingDwell('  \n '), isNull);
    expect(readingDwell('one  two\n three'), const Duration(milliseconds: 150));
    expect(readingDwell('字' * 65), const Duration(milliseconds: 150));
  });
  test('writer waits for visible reading and restarts after a seek', () async {
    final starts = <int>[], ends = <int>[];
    var time = Duration.zero;
    final api = Api(
      Uri.parse('https://example.test'),
      client: MockClient((r) async {
        if (r.method == 'DELETE') return http.Response('', 204);
        final body = jsonDecode(r.body) as Json;
        if (r.url.path.endsWith('/writer')) {
          starts.add(body['offset'] as int);
          return http.Response(
            jsonEncode({
              'epoch': 'sample',
              'offset': body['offset'],
              'expiresAt': 1,
            }),
            200,
          );
        }
        ends.add(body['end'] as int);
        return http.Response(jsonEncode({...body, 'expiresAt': 1}), 200);
      }),
    );
    addTearDown(api.close);
    final journal = ReadingJournal(
      Progress(api, 'e', 'user'),
      null,
      clock: () => time,
    );
    const text = 'One two three. Four five six. Seven eight nine.';
    await journal.observe('a', text, 0, 14);
    time = const Duration(milliseconds: 149);
    await journal.step();
    expect(ends, isEmpty);
    time += const Duration(milliseconds: 2);
    await journal.step();
    expect(ends, [14]);
    await journal.observe('a', text, 30, text.length);
    time += const Duration(milliseconds: 180);
    await journal.close();
    expect(starts, [0, 30]);
    expect(ends, [14, text.length]);
  });
  test(
    'lost checkpoint reply is resolved before writing the next one',
    () async {
      final keys = <String>[], offsets = <int>[];
      final api = Api(
        Uri.parse('https://example.test'),
        client: MockClient((r) async {
          keys.add(r.headers['Idempotency-Key']!);
          final body = jsonDecode(r.body) as Json;
          offsets.add(body['offset'] as int);
          if (keys.length == 1) throw http.ClientException('Lost');
          return http.Response(
            jsonEncode({...body, 'revision': keys.length - 1}),
            200,
          );
        }),
      );
      addTearDown(api.close);
      final journal = ReadingJournal(Progress(api, 'e', 'user'), null);
      await expectLater(
        journal.save((href: 'a', offset: 2)),
        throwsA(isA<ApiFailure>()),
      );
      expect(await journal.save((href: 'a', offset: 8)), isTrue);
      expect(offsets, [2, 2, 8]);
      expect(keys[0], keys[1]);
      expect(keys[2], isNot(keys[0]));
      expect(journal.revision, 2);
    },
  );
}

Discovery homeOf(Json value) => Discovery(
  Home.fromJson({
    'readerName': 'Reader',
    'canRead': true,
    'books': <Json>[],
    'notes': <Json>[],
    ...value,
  }),
);
