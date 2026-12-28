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

  void arriving(String name, Future<void> Function(PhoneTour tour) body) =>
      testWidgets(name, (tester) {
        addTearDown(
          tester.platformDispatcher.clearAccessibilityFeaturesTestValue,
        );
        return PhoneTour.run(tester, (tour) async {
          tester.platformDispatcher.accessibilityFeaturesTestValue =
              const FakeAccessibilityFeatures(accessibleNavigation: true);
          await tester.pump();
          await reachFocusChapterEnd(tour);
          await tester.pump(const Duration(milliseconds: 1900));
          expect(find.text('Continue'), findsWidgets);
          expect(find.text('Look back'), findsNothing);
          await body(tour);
        }, screen: _phone);
      });

  Future<void> optionsJoin(WidgetTester tester) async {
    for (var i = 0; i < 6; i++) {
      await tester.pump(const Duration(milliseconds: 50));
    }
    expect(find.text('Look back'), findsOneWidget);
    expect(find.text('Done'), findsOneWidget);
  }

  arriving('a finger on Continue is kept while the other choices join', (
    tour,
  ) async {
    final tester = tour.tester, r = tour.focused, at = r.section;
    final finger = await tester.startGesture(
      tester.getCenter(find.text('Continue').first),
    );
    await optionsJoin(tester);
    await finger.up();
    await _wait(tester, 2);
    expect(r.section, at + 1);
    r.pause();
  });

  arriving('a screen reader stays on Continue while the other choices join', (
    tour,
  ) async {
    final tester = tour.tester, reading = tester.ensureSemantics();
    await tester.pump();
    final button = find.bySemanticsLabel('Continue');
    final before = tester.getSemantics(button);
    await optionsJoin(tester);
    expect(tester.getSemantics(button).id, before.id);
    expect(before.attached, isTrue);
    reading.dispose();
  });

  arriving('the keyboard stays on Continue while the other choices join', (
    tour,
  ) async {
    final tester = tour.tester;
    final node = Focus.of(tester.element(find.text('Continue').first))
      ..requestFocus();
    await tester.pump();
    expect(node.hasPrimaryFocus, isTrue);
    await optionsJoin(tester);
    expect(node.hasPrimaryFocus, isTrue);
    expect(Focus.of(tester.element(find.text('Continue').first)), same(node));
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
