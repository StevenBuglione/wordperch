import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/drop_split.dart';
import 'package:wordperch_playground/reader/corners/icons.dart';
import 'package:wordperch_playground/reader/corners/room.dart';
import 'package:wordperch_playground/reader/corners/view_button.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/ui/glass_pane.dart';

import 'support/phone_tour.dart';

typedef _Body = Future<void> Function(PhoneTour tour, Offset home);

Future<void> _open(WidgetTester tester, _Body body, {bool still = false}) {
  if (still) {
    tester.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(tester.platformDispatcher.clearAccessibilityFeaturesTestValue);
  }
  return PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
    final book = await tour.session.catalog.book('test');
    await tour.show(ReadingPage(tour.session, book, null));
    await tour.settle(40);
    final context = tester.element(find.byType(ViewButton));
    await body(tour, CornerRoom.of(context).view.center);
  });
}

Future<void> _frames(WidgetTester tester, int count) async {
  for (var i = 0; i < count; i++) {
    await tester.pump(const Duration(milliseconds: 16));
  }
}

int _circles(WidgetTester tester) {
  final pane = find.descendant(
    of: find.byType(ViewButton),
    matching: find.byType(GlassPane),
  );
  return tester.widget<GlassPane>(pane).shapes(const Size(402, 874)).length;
}

bool _isOpen(WidgetTester tester) =>
    tester.state<ViewButtonState>(find.byType(ViewButton)).open;

String _way(WidgetTester tester) =>
    tester.widget<ViewButton>(find.byType(ViewButton)).way.name;

void main() {
  test('The drops are one piece near the corner and apart at the end', () {
    expect(DropSplit.melt(0), 0);
    expect(DropSplit.melt(.5), greaterThan(30));
    expect(DropSplit.melt(1), 0);
    expect(DropSplit.melt(.5, named: 1), 0);
    const home = Offset(46, 822);
    final first = DropSplit.drop(home, 1, 1),
        second = DropSplit.drop(home, 2, 1);
    expect(home.dy - 22 - first.bottom, DropSplit.apart);
    expect(first.top - second.bottom, DropSplit.apart);
  });

  test('A drop shows its icon only once it is clear of the one below', () {
    for (var out = 0.0; out <= 1; out += .01) {
      if (DropSplit.seen(out) == 0) continue;
      expect(DropSplit.pitch * out, greaterThan(CornerSymbol.size));
    }
    expect(DropSplit.seen(DropSplit.parted), 1);
  });

  testWidgets('A tap splits the button and leaves the page where it was', (
    tester,
  ) async {
    await _open(tester, (tour, home) async {
      final page = tester.getRect(find.byType(PageBody).first);
      expect(_circles(tester), 1);
      await tester.tapAt(home);
      await _frames(tester, 7);
      expect(_circles(tester), 3);
      expect(find.text('Focus'), findsOne);
      await tour.settle(60);
      expect(_circles(tester), 5);
      expect(tester.getRect(find.byType(PageBody).first), page);
      await tester.tapAt(const Offset(300, 400));
      await tour.settle(60);
      expect(_isOpen(tester), isFalse);
      expect(_circles(tester), 1);
      expect(_way(tester), 'page');
      expect(tester.getRect(find.byType(PageBody).first), page);
    });
  });

  testWidgets('A second tap catches the split halfway and takes it back', (
    tester,
  ) async {
    await _open(tester, (tour, home) async {
      await tester.tapAt(home);
      await _frames(tester, 7);
      expect(_circles(tester), 3);
      await tester.tapAt(home);
      expect(_isOpen(tester), isFalse);
      await tour.settle(60);
      expect(_circles(tester), 1);
      expect(_way(tester), 'page');
    });
  });

  for (final (rank, way) in [(1, 'listen'), (2, 'focus')]) {
    testWidgets('Hold, slide and let go picks $way in one motion', (
      tester,
    ) async {
      await _open(tester, (tour, home) async {
        final finger = await tester.startGesture(home);
        await tester.pump(const Duration(milliseconds: 260));
        expect(_isOpen(tester), isTrue);
        await tour.settle(30);
        await finger.moveTo(DropSplit.middle(home, rank, 1));
        await tour.settle(4);
        final button = tester.state<ViewButtonState>(find.byType(ViewButton));
        await finger.up();
        await tester.pump();
        expect(_way(tester), way);
        expect(
          tester.state<ViewButtonState>(find.byType(ViewButton)),
          same(button),
        );
        expect(_circles(tester), greaterThan(1));
        await tour.settle(80);
        expect(_isOpen(tester), isFalse);
        expect(_circles(tester), 1);
      });
    });
  }

  testWidgets('Letting go over nothing picks nothing', (tester) async {
    await _open(tester, (tour, home) async {
      final finger = await tester.startGesture(home);
      await tester.pump(const Duration(milliseconds: 260));
      await tour.settle(30);
      await finger.moveTo(const Offset(330, 300));
      await finger.up();
      await tour.settle(60);
      expect(_isOpen(tester), isFalse);
      expect(_way(tester), 'page');
    });
  });

  testWidgets('Reduce Motion shows the circles in place', (tester) async {
    await _open(tester, still: true, (tour, home) async {
      await tester.tapAt(home);
      await tour.settle(2);
      expect(_circles(tester), 5);
      final first = DropSplit.middle(home, 1, 1);
      final listen = find.bySemanticsLabel('Listen').first;
      expect(tester.getCenter(listen), within(distance: 1, from: first));
      await tour.settle(20);
      await tester.tapAt(const Offset(300, 400));
      await tour.settle(20);
      expect(_circles(tester), 1);
    });
  });
}
