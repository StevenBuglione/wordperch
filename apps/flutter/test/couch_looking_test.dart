import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/reader/front/couch/book.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/couch.dart';

void main() {
  testWidgets('looking at Home and at books never records one as opened', (
    tester,
  ) async {
    final opened = <String>[];
    http.Response? watch(http.BaseRequest asked) {
      final path = asked.url.path;
      final opens =
          path.endsWith('/open') ||
          path.endsWith('/prepare') &&
              asked.url.queryParameters['opening'] != 'false';
      if (asked.method == 'POST' && opens) opened.add('${asked.url}');
      return null;
    }

    await Couch.app(tester, (couch) async {
      await couch.settle(40);
      await couch.along(Remote.arrowRight, 'About this book', most: 4);
      await couch.press(Remote.select);
      await couch.settle(40);
      expect(find.byType(CouchBook), findsOneWidget);
      await couch.back();
      await couch.settle();
      await couch.press(Remote.arrowDown, 2);
      await couch.press(Remote.arrowRight, 2);
      await couch.settle();
      await couch.press(Remote.select);
      await couch.settle(40);
      expect(find.byType(CouchBook), findsOneWidget);
      expect(opened, isEmpty);

      await couch.press(Remote.select);
      await couch.settle(40);
      expect(find.byType(ReadingPage), findsOneWidget);
      expect(opened, isNotEmpty);
    }, replies: {'*': watch});
  });

  testWidgets('Home tells about an unopened book without preparing it', (
    tester,
  ) async {
    Map<String, Object> book(int id) => {
      'id': '$id',
      'title': 'Book $id',
      'author': 'Arden Vale',
      'library': 'Stories',
      'progressPercent': 0,
      'coverPath': '',
      'percent': 0,
    };
    for (final told in [true, false]) {
      final asked = <String>[];
      await Couch.app(
        tester,
        (couch) async {
          await couch.settle(40);
          expect(
            find.text('A keeper counts the ships that never come back.'),
            told ? findsOneWidget : findsNothing,
          );
          expect(
            find.text('Arden Vale \u00b7 Mystery \u00b7 Sea stories'),
            told ? findsOneWidget : findsNothing,
          );
          expect(find.text('Book 1'), findsWidgets);
          expect(
            asked.where((path) => path.endsWith('/books/1')),
            hasLength(1),
          );
          expect(asked.where((path) => path.endsWith('/detail')), isEmpty);
          expect(asked.where((path) => path.endsWith('/prepare')), isEmpty);
        },
        replies: {
          'display/home': {
            'readerName': 'Reader',
            'notes': <Object>[],
            'canRead': true,
            'reading': <Object>[],
            'books': [for (var i = 1; i < 4; i++) book(i)],
          },
          '*': (http.BaseRequest request) {
            final path = request.url.path;
            asked.add(path);
            if (!RegExp(r'/display/books/\d$').hasMatch(path)) return null;
            return told
                ? http.Response(
                    jsonEncode({
                      ...book(int.parse(path.split('/').last)),
                      'summary':
                          'A keeper counts the ships that never come back.',
                      'genres': ['Mystery', 'Sea stories', 'Classics'],
                    }),
                    200,
                    headers: {'content-type': 'application/json'},
                  )
                : http.Response('{}', 404);
          },
        },
      );
    }
  });
}
