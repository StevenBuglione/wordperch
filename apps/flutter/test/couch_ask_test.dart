import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/asking_page.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/front/couch/home.dart';
import 'package:wordperch_playground/reader/intelligence/problem_words.dart';

import 'support/couch.dart';

const _asked = 'Ask about The River Gate';

Future<Finder> _write(WidgetTester tester, Couch couch) async {
  final at = find.byType(CouchHome).evaluate().single;
  final home = at.widget as CouchHome;
  showPage<void>(
    at,
    askingPage(
      at,
      home.session,
      (words) => words.appTabAsk,
      book: home.home.featured!,
    ),
  ).ignore();
  await couch.settle();
  expect(couch.focused, _asked);
  await couch.press(Remote.select);
  await couch.settle();
  return find.byType(TextField);
}

void main() {
  testWidgets(
    'OK on the TV question field keeps saying what to ask about',
    (tester) => Couch.app(tester, (couch) async {
      final field = await _write(tester, couch);
      expect(
        find.descendant(of: field, matching: find.text(_asked)),
        findsOneWidget,
      );
      expect(tester.widget<TextField>(field).decoration?.filled, isFalse);
      expect(tester.takeException(), isNull);
    }),
  );

  testWidgets(
    'the TV question page says why a message past the limit was not sent',
    (tester) => Couch.app(tester, (couch) async {
      final field = await _write(tester, couch);
      await tester.enterText(field, 'a' * 12001);
      await couch.settle();
      expect(find.text('Too long: 12,001 of 12,000 characters'), findsOne);
      await tester.testTextInput.receiveAction(TextInputAction.send);
      await couch.settle();
      expect(find.textContaining(tooLong), findsOne);
      expect(tester.takeException(), isNull);
    }),
  );
}
