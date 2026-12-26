import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';

import 'support/phone_tour.dart';

const Json _found = {
  'highlights': [
    {
      'id': 'h1',
      'bookId': 'b1',
      'bookTitle': 'The River Gate',
      'quote': 'The lamp went out.',
      'body': 'Why? #promise',
      'createdAt': 1,
    },
    {
      'id': 'h2',
      'bookId': 'b2',
      'bookTitle': 'Salt and Iron',
      'quote': 'The mine was silent.',
      'body': '',
      'createdAt': 1,
    },
  ],
  'total': 2,
  'books': [
    {'id': 'b1', 'title': 'The River Gate', 'count': 1},
    {'id': 'b2', 'title': 'Salt and Iron', 'count': 1},
  ],
  'tags': ['promise'],
};

const _day = 86400;

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> opened(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour, List<Uri> asked) body,
  ) async {
    final asked = <Uri>[];
    http.Response keep(http.BaseRequest request) {
      asked.add(request.url);
      final file = request.url.path.endsWith('/export');
      return file
          ? http.Response('the file', 200)
          : http.Response(
              jsonEncode(_found),
              200,
              headers: {'content-type': 'application/json'},
            );
    }

    await PhoneTour.run(
      tester,
      screen: const Size(402, 874),
      replies: {'GET highlights': keep, 'GET highlights/export': keep},
      (tour) async {
        await tour.visit(['highlights']);
        await tour.settle(20);
        await body(tour, asked);
      },
    );
  }

  testWidgets('one page lists every book and asks for what is chosen', (
    tester,
  ) async {
    await opened(tester, (tour, asked) async {
      expect(find.textContaining('The lamp went out.'), findsOneWidget);
      expect(find.textContaining('The mine was silent.'), findsOneWidget);
      expect(asked.last.queryParameters, isEmpty);

      await tour.tap('All books');
      await tour.tap('Salt and Iron');
      expect(asked.last.queryParameters, {'book': 'b2'});

      await tour.tap('All tags');
      await tour.tap('#promise');
      expect(asked.last.queryParameters, {'book': 'b2', 'tag': 'promise'});

      await tour.tap('Any time');
      await tour.tap('Past week');
      final from = int.parse(asked.last.queryParameters['from']!);
      final now = DateTime.now().millisecondsSinceEpoch ~/ 1000;
      expect(now - from, closeTo(7 * _day, 600));

      await tour.tap('Show all');
      expect(asked.last.queryParameters, isEmpty);

      await tester.enterText(find.byType(EditableText).first, 'lamp');
      await tour.settle(20);
      expect(asked.last.queryParameters, {'q': 'lamp'});
    });
  });

  for (final (name, format) in [('Markdown', 'markdown'), ('CSV', 'csv')]) {
    testWidgets('$name holds the chosen book and goes to the share sheet', (
      tester,
    ) async {
      final shared = <Object?>[];
      const phone = MethodChannel('wordperch/installation');
      final messenger = tester.binding.defaultBinaryMessenger
        ..setMockMethodCallHandler(phone, (call) async {
          if (call.method == 'shareText') shared.add(call.arguments);
          return true;
        });
      addTearDown(() => messenger.setMockMethodCallHandler(phone, null));
      await opened(tester, (tour, asked) async {
        await tour.tap('All books');
        await tour.tap('Salt and Iron');
        await tour.tap('Export highlights');
        await tour.tap(name);
        await tour.tap('Share');
        expect(asked.last.path, endsWith('/highlights/export'));
        expect(asked.last.queryParameters, {'book': 'b2', 'format': format});
        expect(shared, ['the file']);
      });
    });
  }
}
