import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/reader/desk/stopped_page.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/couch.dart';

Future<void> _to(Couch couch, String tab) async {
  await couch.press(Remote.arrowUp);
  await couch.along(Remote.arrowRight, tab);
  await couch.settle();
}

http.Response? _place(http.BaseRequest asked) =>
    asked.method == 'GET' && asked.url.path.endsWith('/progress')
    ? http.Response(
        jsonEncode({'href': 'b', 'offset': 420, 'revision': 3}),
        200,
        headers: {'content-type': 'application/json'},
      )
    : null;

void main() {
  testWidgets('the TV leads with the home page, the library and search only', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      for (final gone in ['Chats', 'Notebook', 'Notes']) {
        expect(find.text(gone), findsNothing);
      }
    });
  });

  testWidgets('where you stopped is told a line at a time and flows on', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await couch.along(Remote.arrowRight, 'Where you stopped', most: 4);
      await couch.press(Remote.select);
      expect(find.byType(StoppedPage), findsOneWidget);
      expect(couch.focused, anyOf('Listen', 'Focus'));
      await couch.walk(
        'Back to the book',
        [Remote.goBack],
        most: 1,
        to: 'Where you stopped',
      );
      expect(find.byType(StoppedPage), findsNothing);
      await couch.press(Remote.select);
      await couch.settle(500);
      expect(find.byType(StoppedPage), findsNothing);
      expect(find.byType(ReadingPage), findsOneWidget);
    }, replies: {'*': _place});
  });

  testWidgets('a book without a saved place goes straight on', (tester) async {
    await Couch.app(tester, (couch) async {
      await couch.along(Remote.arrowRight, 'Where you stopped', most: 4);
      await couch.press(Remote.select);
      await couch.settle(20);
      expect(find.byType(StoppedPage), findsNothing);
      expect(find.byType(ReadingPage), findsOneWidget);
    });
  });

  testWidgets('settings are eleven rows, all whole, and Back keeps the row', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      await _to(couch, 'Account');
      await couch.walk(
        'To Settings',
        [Remote.select, Remote.arrowDown, Remote.arrowDown, Remote.select],
        most: 4,
        to: 'Page color, Perch',
      );
      final seen = {couch.focused};
      for (var i = 0; i < 14; i++) {
        await couch.press(Remote.arrowDown);
        seen.add(couch.focused);
        expect(couch.place.bottom, lessThan(540 - 24));
      }
      expect(seen, hasLength(11));
      await couch.press(Remote.arrowUp, 10);
      await couch.walk(
        'Another page color',
        [Remote.select, Remote.arrowDown, Remote.select, Remote.goBack],
        most: 4,
        to: 'Page color, Mist',
      );
    });
  });

  testWidgets('disconnecting asks first and stays by default', (tester) async {
    await Couch.app(tester, (couch) async {
      await _to(couch, 'Account');
      await couch.press(Remote.select);
      await couch.press(Remote.arrowDown, 3);
      expect(couch.focused, 'Disconnect TV');
      await couch.press(Remote.select);
      expect(couch.focused, 'Stay');
    });
  });
}
