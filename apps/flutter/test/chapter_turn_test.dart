import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/focus/frame.dart';

import 'support/phone_pages.dart';
import 'support/phone_tour.dart';

const _phone = Size(402, 874);
const _step = Duration(milliseconds: 100);

Future<void> _wait(WidgetTester tester, int seconds) async {
  for (var i = 0; i < seconds * 10; i++) {
    await tester.pump(_step);
  }
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  void turn(String name, Future<void> Function(PhoneTour tour) body) =>
      testWidgets(
        name,
        (tester) => PhoneTour.run(tester, (tour) async {
          await finishFocusChapter(tour);
          expect(tour.focused.turns.active, isTrue);
          await body(tour);
        }, screen: _phone),
      );

  turn('left alone, the next chapter starts by itself', (tour) async {
    final r = tour.focused, at = r.section;
    await _wait(tour.tester, 11);
    expect(r.section, at + 1);
    expect(r.turns.active, isFalse);
    expect(r.playing, isTrue);
    r.pause();
  });

  turn('a tap anywhere makes it wait', (tour) async {
    final r = tour.focused, at = r.section;
    await tour.tester.tapAt(const Offset(200, 300));
    await _wait(tour.tester, 20);
    expect(r.section, at);
    expect(r.turns.active, isTrue);
    expect(find.text('Look back'), findsOneWidget);
  });

  testWidgets('with a screen reader on it waits until someone chooses', (
    tester,
  ) {
    addTearDown(tester.platformDispatcher.clearAccessibilityFeaturesTestValue);
    return PhoneTour.run(tester, (tour) async {
      tester.platformDispatcher.accessibilityFeaturesTestValue =
          const FakeAccessibilityFeatures(accessibleNavigation: true);
      await tester.pump();
      await finishFocusChapter(tour);
      final r = tour.focused, at = r.section;
      await _wait(tester, 20);
      expect(r.section, at);
      expect(r.turns.active, isTrue);
      expect(find.text('Look back'), findsOneWidget);
      await tester.tap(find.text('Continue').first);
      await _wait(tester, 2);
      expect(r.section, at + 1);
      r.pause();
    }, screen: _phone);
  });

  turn('the play key goes on instead of starting over', (tour) async {
    final r = tour.focused, at = r.section;
    r.toggle();
    await _wait(tour.tester, 2);
    expect(r.section, at + 1);
    expect(r.playing, isTrue);
    r.pause();
  });

  turn('the title on the page is not read out again', (tour) async {
    final r = tour.focused;
    final title = r.turns.turn!.title;
    r.toggle();
    await tour.tester.pump();
    await tour.tester.pump(const Duration(milliseconds: 830));
    await tour.tester.pump();
    expect(r.text.trimLeft(), startsWith(title));
    expect(r.playback.position, greaterThanOrEqualTo(title.length));
    r.pause();
  });

  turn('done leaves the book', (tour) async {
    await tour.tester.tapAt(const Offset(200, 300));
    await tour.settle();
    await tour.tester.tap(find.text('Done'));
    await tour.settle();
    expect(find.byType(FocusFrame), findsNothing);
  });
}
