import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/reader/finished_book.dart';
import 'package:wordperch_playground/reader/front/couch/ways.dart';

import 'support/couch.dart';

void main() {
  testWidgets('the page after a book opens with its first rating lit', (
    tester,
  ) async {
    final marked = Completer<http.Response>();
    final sent = <String>[];
    await Couch.app(
      tester,
      replies: {
        'PUT display/me/books/test/marks': (http.BaseRequest asked) async {
          sent.add((asked as http.Request).body);
          if (sent.length == 1) return marked.future;
          return http.Response(
            '{"rating":"loved"}',
            200,
            headers: {'content-type': 'application/json'},
          );
        },
      },
      (couch) async {
        final ways = find.byType(CouchWays);
        final home = tester.element(ways);
        final session = tester.widget<CouchWays>(ways).session;
        unawaited(
          finishBook(
            home,
            session,
            CatalogBook.fromJson(const {
              'id': 'test',
              'title': 'Salt Roads',
              'library': 'sample',
            }),
          ),
        );
        await couch.settle();
        expect(find.byType(FinishedBook), findsOneWidget);
        expect(couch.lit, ['Loved it']);
        await couch.press(Remote.select);
        expect(sent, hasLength(1));
        marked.complete(
          http.Response(
            '{"finished":true}',
            200,
            headers: {'content-type': 'application/json'},
          ),
        );
        await couch.settle();
        expect(couch.lit, ['Loved it']);
        await couch.press(Remote.select);
        await couch.settle();
        expect(sent.last, contains('loved'));
        expect(couch.lit, ['Loved it']);
      },
    );
  });

  testWidgets('the TV keeps the note a reader wrote to themselves', (
    tester,
  ) async {
    Json? details;
    await Couch.app(
      tester,
      replies: {
        'display/books/test/detail': () => details == null
            ? null
            : http.Response(
                jsonEncode(details),
                200,
                headers: {'content-type': 'application/json'},
              ),
      },
      (couch) async {
        final ways = find.byType(CouchWays);
        final session = tester.widget<CouchWays>(ways).session;
        details = {
          ...await session.catalog.details('test'),
          'notes': [
            {'id': 'n', 'body': 'Ask Ana about this', 'quote': 'the salt road'},
          ],
        };
        unawaited(
          finishBook(
            tester.element(ways),
            session,
            CatalogBook.fromJson(details!['book'] as Json),
          ),
        );
        await couch.settle();
        expect(find.text('How was it?'), findsOneWidget);
        expect(find.textContaining('Ask Ana'), findsNothing);
        expect(find.textContaining('the salt road'), findsNothing);
      },
    );
  });
}
