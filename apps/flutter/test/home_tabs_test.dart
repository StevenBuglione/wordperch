import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/dock_scroll.dart';
import 'package:wordperch_playground/reader/front/reading_button.dart';
import 'package:wordperch_playground/reader/held_bar.dart';
import 'package:wordperch_playground/reader/phone_bar.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';
import 'package:wordperch_playground/ui/phone_tabs.dart';

import 'support/evening.dart';
import 'support/phone_tour.dart';

typedef Frame = ({double folded, double bar});

void main() {
  setUpAll(PhoneTour.loadFonts);

  double folded(WidgetTester tester) => tester
      .widget<PhoneTabFold>(
        find.byType(PhoneTabFold, skipOffstage: false).first,
      )
      .places(362)
      .folded;

  Frame frame(WidgetTester tester) => (
    folded: folded(tester),
    bar: GlassFade.of(
      tester.element(find.byType(HeldBar, skipOffstage: false).first),
    ),
  );

  Future<void> home(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour, Finder resume, List<Frame> seen) look,
  ) => evening(tester, (evening) async {
    final tour = evening.tour;
    await tester.binding.handlePopRoute();
    await tour.settle(40);
    final resume = find.widgetWithText(ReadingButton, 'Resume').first;
    await look(tour, resume, []);
  });

  Future<void> watch(WidgetTester tester, List<Frame> seen, int frames) async {
    for (var i = 0; i < frames; i++) {
      await tester.pump(const Duration(milliseconds: 16));
      seen.add(frame(tester));
    }
  }

  Future<void> pull(
    WidgetTester tester,
    List<Frame> seen,
    double by,
    int steps,
  ) async {
    final finger = await tester.startGesture(const Offset(200, 500));
    for (var i = 0; i < steps; i++) {
      await finger.moveBy(Offset(0, by));
      await tester.pump(const Duration(milliseconds: 16));
      seen.add(frame(tester));
    }
    await finger.up();
    await watch(tester, seen, 50);
  }

  void neverEmpty(List<Frame> seen) {
    for (final (at, frame) in seen.indexed) {
      expect(
        frame.bar,
        greaterThanOrEqualTo(frame.folded.clamp(0, 1) - .02),
        reason: 'frame $at of ${seen.length}: $frame',
      );
    }
  }

  void oneMovement(List<Frame> seen) {
    final moving = seen.where((f) => f.folded > .02 && f.folded < .98);
    expect(moving.length, greaterThan(3));
    expect(moving.every((f) => f.bar > 0), isTrue);
  }

  testWidgets('the tabs stay whole while Resume is on screen', (tester) async {
    await home(tester, (tour, resume, seen) async {
      await pull(tester, seen, -10, 14);
      expect(tester.getCenter(resume).dy, greaterThan(110));
      final dock = DockScroll.of(
        tester.element(find.byType(ScrollingPhoneBar).first),
      );
      expect(dock.compact.value, isTrue);
      expect(dock.squeeze.value, 0);
      expect(seen.toSet(), {(folded: 0.0, bar: 0.0)});
    });
  });

  testWidgets('they shrink as the bar arrives and open as it leaves', (
    tester,
  ) async {
    await home(tester, (tour, resume, seen) async {
      final scroll = Scrollable.of(tester.element(resume)).position;
      await pull(tester, seen, -18, 38);
      expect(seen.first, (folded: 0.0, bar: 0.0));
      expect(seen.last.folded, closeTo(1, .01));
      expect(seen.last.bar, 1);
      neverEmpty(seen);
      oneMovement(seen);

      seen.clear();
      scroll.jumpTo(0);
      await watch(tester, seen, 50);
      expect(seen.last.folded, closeTo(0, .01));
      expect(seen.last.bar, 0);
      neverEmpty(seen);
      oneMovement(seen);
    });
  });

  testWidgets('no frame is empty however the finger goes', (tester) async {
    await home(tester, (tour, resume, seen) async {
      for (final (by, steps) in [
        (-18.0, 38),
        (6.0, 12),
        (18.0, 40),
        (-3.0, 60),
        (-20.0, 20),
        (25.0, 30),
      ]) {
        await pull(tester, seen, by, steps);
      }
      neverEmpty(seen);
      expect(seen.last, (folded: 0.0, bar: 0.0));
    });
  });

  testWidgets('a page opened from Home leaves the tabs whole', (tester) async {
    await home(tester, (tour, resume, seen) async {
      await pull(tester, seen, -10, 14);
      seen.clear();
      Navigator.of(
        tester.element(resume),
      ).push(MaterialPageRoute<void>(builder: (_) => const SizedBox.expand()));
      await watch(tester, seen, 40);
      expect(seen.map((f) => f.folded).toSet(), {0.0});
    });
  });
}
