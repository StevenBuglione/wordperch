import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/highlights.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/highlights/index.dart';

void main() {
  test('highlights read again never empty the page on the way', () async {
    var rows = ['one', 'two'];
    var away = false;
    final api = Api(
      Uri.parse('https://example.test'),
      client: MockClient((request) async {
        if (away) throw http.ClientException('no network');
        return http.Response(
          jsonEncode({
            'highlights': [
              for (final id in rows) {'id': id},
            ],
            'books': <Object>[],
            'tags': <Object>[],
            'total': rows.length,
          }),
          200,
          headers: {'content-type': 'application/json'},
        );
      }),
    );
    final index = HighlightIndex(Highlights(api))..reset();
    await pumpEventQueue();
    List<Object?> shown() => [for (final row in index.rows) row['id']];
    expect(shown(), ['one', 'two']);
    var emptied = false, loading = false;
    index.addListener(() {
      emptied |= index.rows.isEmpty;
      loading |= index.loading;
    });
    rows = ['three', 'one', 'two'];
    await index.renew();
    expect(shown(), ['three', 'one', 'two']);
    expect(index.total, 3);
    away = true;
    await index.renew();
    expect(shown(), ['three', 'one', 'two']);
    expect((emptied, loading, index.error), (false, false, null));
    index.dispose();
  });

  test('a second look that finds no server keeps what is shown', () async {
    final shown = Future.value('the book');
    const away = ApiFailure(0, 'network'), gone = ApiFailure(404, 'gone');
    expect(await orKept(Future<String>.error(away), shown), 'the book');
    await expectLater(orKept(Future<String>.error(gone), shown), throwsA(gone));
    await expectLater(orKept(Future<String>.error(away), null), throwsA(away));
    expect(await orKept(Future.value('newer'), shown), 'newer');
  });
}
