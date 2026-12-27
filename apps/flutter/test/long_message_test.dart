import 'dart:math' as math;

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/ask.dart';
import 'package:wordperch_playground/reader/asking_page.dart';
import 'package:wordperch_playground/reader/intelligence/problem_words.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  final box = find.byType(TextField).last;
  String typed(WidgetTester tester) =>
      tester.widget<TextField>(box).controller!.text;

  Future<void> type(PhoneTour tour, WidgetTester tester, int letters) async {
    await tester.showKeyboard(box);
    for (var at = typed(tester).length; at < letters;) {
      at = math.min(at + 600, letters);
      tester.testTextInput.enterText('a' * at);
      await tester.idle();
    }
    await tour.settle();
  }

  testWidgets(
    'a chat shows the length near the limit and keeps a message past it in the box',
    (tester) =>
        PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
          await tour.show(
            askingPage(tour.context, tour.session, 'Ask', book: tour.book),
          );
          await type(tour, tester, 2500);
          expect(find.textContaining('characters'), findsNothing);
          await type(tour, tester, 11500);
          expect(find.text('11,500 of 12,000 characters'), findsOne);
          await type(tour, tester, 12001);
          expect(find.text('Too long: 12,001 of 12,000 characters'), findsOne);
          await tour.tap('Send');
          await tour.settle();
          expect(typed(tester).length, 12001);
          await tester.enterText(box, 'a' * 12000);
          await tour.settle();
          await tour.tap('Send');
          await tour.settle(40);
          expect(typed(tester), isEmpty);
          expect(find.textContaining('characters'), findsNothing);
        }),
  );

  testWidgets(
    'the older question page says why a message past the limit was not sent',
    (tester) => PhoneTour.run(tester, screen: const Size(402, 874), (
      tour,
    ) async {
      await tour.show(Scaffold(body: AskPage(tour.session, book: tour.book)));
      await tester.enterText(box, 'a' * 12001);
      await tour.settle();
      expect(find.text('Too long: 12,001 of 12,000 characters'), findsOne);
      await tour.tap('Send');
      await tour.settle();
      expect(find.textContaining(tooLong), findsOne);
      expect(typed(tester).length, 12001);
    }),
  );
}
