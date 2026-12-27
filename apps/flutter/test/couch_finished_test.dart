import 'dart:async';
import 'dart:convert';

import 'package:flutter/widgets.dart' show ModalRoute;
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/discovery.dart';
import 'package:wordperch_playground/reader/finished_book.dart';
import 'package:wordperch_playground/reader/front/couch/finished.dart';
import 'package:wordperch_playground/reader/front/couch/ways.dart';
import 'package:wordperch_playground/reader/player_pull.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/couch.dart';

void main() {
  testWidgets(
    'the page after a book has its light on the next one, and rates above it',
    (tester) async {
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
          expect(couch.lit, ['The Last Light, Mae Linden']);
          expect(find.text('Finished today'), findsOneWidget);
          expect(find.text('Read next'), findsOneWidget);
          await couch.press(Remote.arrowUp);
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
    },
  );

  for (final scale in [1.3, 1.5, 2.0]) {
    testWidgets('the page fits with text at $scale', (tester) async {
      await Couch.app(tester, textScale: scale, (couch) async {
        final ways = find.byType(CouchWays);
        final session = tester.widget<CouchWays>(ways).session;
        unawaited(
          finishBook(
            tester.element(ways),
            session,
            CatalogBook.fromJson(const {
              'id': 'test',
              'title': 'Salt Roads',
              'library': 'sample',
            }),
          ),
        );
        await couch.settle();
        expect(tester.takeException(), isNull);
        expect(find.text('How was it?'), findsOneWidget);
        await couch.press(Remote.arrowUp);
        expect(couch.lit, ['Loved it']);
      });
    });
  }

  testWidgets('one press reads on in the next book', (tester) async {
    await Couch.app(tester, (couch) async {
      final ways = find.byType(CouchWays);
      final session = tester.widget<CouchWays>(ways).session;
      unawaited(
        finishBook(
          tester.element(ways),
          session,
          CatalogBook.fromJson(const {
            'id': 'test',
            'title': 'Salt Roads',
            'library': 'sample',
          }),
        ),
      );
      await couch.settle();
      await couch.press(Remote.select);
      await couch.settle(20);
      final page = ModalRoute.of(tester.element(find.byType(ReadingPage)));
      expect((page! as ReaderRoute).listening, isFalse);
      expect(find.byType(FinishedBook), findsNothing);
    });
  });

  group('what comes next', () {
    CatalogBook book(String id, {String? by, String? status}) =>
        CatalogBook.fromJson({
          'id': id,
          'title': id,
          'library': '',
          'author': ?by,
          'status': ?status,
        });
    Details done(List<CatalogBook> series, {String? named = 'Harbour'}) =>
        Details.fromJson({
          'book': {
            'id': 'b1',
            'title': 'b1',
            'library': '',
            'author': 'Mae Linden',
          },
          'series': {
            'name': ?named,
            'books': [
              for (final one in series)
                {
                  'id': one.id,
                  'title': one.title,
                  'library': '',
                  'status': one.status,
                },
            ],
          },
        });
    List<(String, String)> next(
      Details details, {
      List<CatalogBook> waiting = const [],
      List<CatalogBook> owned = const [],
    }) => [
      for (final one in nextBooks(
        details,
        waiting: waiting,
        titles: owned,
        inSeries: (name) => 'Next in ${name ?? 'the series'}',
        upNext: 'Up next',
        owned: 'In your library',
      ))
        (one.book.id, one.reason),
    ];

    test('the series goes on first, then the author, then what waits', () {
      expect(
        next(
          done([book('b0'), book('b1'), book('b2'), book('b3')]),
          waiting: [
            book('w'),
            book('m', by: 'Mae Linden'),
          ],
          owned: [book('o'), book('b2'), book('w')],
        ),
        [
          ('b2', 'Next in Harbour'),
          ('m', 'Mae Linden'),
          ('w', 'Up next'),
          ('o', 'In your library'),
        ],
      );
    });

    test('nothing that was read comes again', () {
      expect(
        next(
          done([book('b1'), book('b2', status: 'finished'), book('b3')]),
          waiting: [
            book('w', status: 'finished'),
            book('b1'),
          ],
        ),
        [('b3', 'Next in Harbour')],
      );
      expect(next(done([], named: null)), isEmpty);
    });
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
