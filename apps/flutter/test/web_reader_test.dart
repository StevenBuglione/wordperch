import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/mini_player.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/page_timeline.dart';
import 'package:wordperch_playground/reader/reading_dock.dart';
import 'package:wordperch_playground/reader/shelf_navigation.dart';
import 'package:wordperch_playground/studio/tablet_review.dart';
import 'package:wordperch_playground/ui/adaptive.dart';

import 'compact_tablet_test.dart' show openTablet;
import 'library_test.dart' show click;
import 'review_test.dart' show button;

void main() {
  const d = Display.web;
  test('Desktop gets guided panels without simulating a touchscreen', () {
    expect(d.wideBrowser, isTrue);
    expect(d.touchTools, isFalse);
    expect(tabletLayouts[d.name], isNull);
    expect(reviewLayouts[d.name], 'landscape');
    expect(Display.tv.wideBrowser, isFalse);
    expect(Display.compact.wideBrowser, isFalse);
  });
  test('Narrow web uses the overlay tours and keyboard controls', () {
    const narrow = Display.compact;
    expect(narrow.browserTools, isTrue);
    expect(narrow.touchTools, isFalse);
    expect(narrow.sidePanels, isFalse);
    expect(tabletLayouts[narrow.name], isNull);
    expect(reviewLayouts[narrow.name], 'portrait');
  });
  test('Browser resizing keeps a single set of navigation controls', () {
    for (final width in [600.0, 799.0, 800.0, 999.0, 1000.0, 1099.0, 1100.0]) {
      for (final height in [760.0, 1280.0]) {
        final screen = browserDisplay(Size(width, height), phoneScreen: false);
        expect(screen.browserTools, isTrue);
        expect(screen.touchTools, isFalse);
        expect(screen.sidePanels, width >= 1000);
      }
    }
  });
  testWidgets('Closing the player keeps the visible shelf in place', (t) async {
    await openTablet(t, d: Display.compact);
    await click(t, 'Listen');
    expect(button('Play').hitTestable(), findsOneWidget);
    await click(t, 'Minimize');
    expect(find.byType(MiniPlayer), findsOneWidget);
    expect(button('Play').hitTestable(), findsOneWidget);
    final shelf = button('The Last Light');
    await t.drag(
      find.byKey(const PageStorageKey('discovery')),
      const Offset(0, -228),
    );
    await t.pumpAndSettle();
    final position = t.getTopLeft(shelf);
    expect(position.dy, lessThan(400));
    await click(t, 'Continue listening');
    await t.binding.handlePopRoute();
    await t.pumpAndSettle();
    expect(find.byType(MiniPlayer), findsNothing);
    expect(t.getTopLeft(shelf).dy, closeTo(position.dy, 1));
    await t.pumpWidget(const SizedBox());
  });
  testWidgets('Narrow web leaves space for the chapter and one reading dock', (
    t,
  ) async {
    await openTablet(t, d: Display.compact);
    await click(t, 'Continue reading');
    final page = find.byType(PageBody);
    final body = t.getRect(page);
    await t.tapAt(body.center);
    await t.pump(const Duration(milliseconds: 370));
    await t.pumpAndSettle();
    final dock = t.getRect(find.byType(ReadingDock));
    expect(dock.center.dx, closeTo(Display.compact.w / 2, 1));
    expect(dock.bottom, lessThanOrEqualTo(Display.compact.h - 16));
    expect(t.getSize(find.byType(PageTimeline)).width, 400);
    expect(t.getBottomLeft(button('More')).dy, lessThan(body.top - 12));
    await click(t, 'Reading mode');
    expect(t.getRect(page), body);
    for (final label in ['Page', 'Focus', 'Listen', 'X-Ray']) {
      expect(
        t.getRect(button(label).hitTestable()).shortestSide,
        greaterThanOrEqualTo(44),
      );
    }
    await t.pumpWidget(const SizedBox());
  });
  for (final d in [Display.compact, Display.web]) {
    group(d.label, () {
      testWidgets(
        'The cover stays centered on the same baseline through Details',
        (t) async {
          await openTablet(t, d: d);
          final art = find.byWidgetPredicate((w) => w is BookCover && w.lifted);
          final home = t.getRect(art.first);
          final navigation = t.getRect(button('Navigation').hitTestable());
          final search = t.getRect(button('Search').hitTestable());
          expect(navigation.center.dy, closeTo(d.browserBarHeight / 2, 1));
          expect((navigation.left + search.right) / 2, closeTo(d.w / 2, 2));
          expect(home.center.dx, closeTo(d.w / 2, 1));
          await click(t, 'Details');
          final details = t.getRect(art.last);
          expect(t.getRect(button('Navigation').hitTestable()), navigation);
          expect(details.center.dx, closeTo(home.center.dx, 1));
          expect(details.bottom, closeTo(home.bottom, 1));
          await t.sendKeyEvent(LogicalKeyboardKey.escape);
          await t.pumpAndSettle();
          expect(t.getRect(art.first), home);
          await click(t, 'Search');
          expect(find.byType(TextField), findsOneWidget);
          await t.enterText(find.byType(TextField), 'Mae');
          await t.pumpAndSettle();
          await t.sendKeyEvent(LogicalKeyboardKey.escape);
          await t.pumpAndSettle();
          expect(find.byType(TextField), findsNothing);
          await click(t, 'Navigation');
          expect(find.text('Authors'), findsOneWidget);
          if (d.narrow) expect(t.getRect(art.first), home);
          await t.sendKeyEvent(LogicalKeyboardKey.escape);
          await t.pumpAndSettle();
          expect(find.text('Authors'), findsNothing);
          expect(t.getRect(art.first), home);
          await t.pumpWidget(const SizedBox());
        },
      );
      testWidgets(
        'Shelf arrows track overflow and preserve the row through Details',
        (t) async {
          await openTablet(t, d: d);
          final row = find.byType(ShelfNavigation).first;
          Finder arrow(String side) => find
              .descendant(of: row, matching: button('Scroll $side'))
              .hitTestable();
          final scroll = t.widget<ShelfNavigation>(row).controller;
          expect(scroll.position.maxScrollExtent, greaterThan(0));
          expect(arrow('left'), findsNothing);
          expect(arrow('right'), findsOneWidget);
          await t.tap(arrow('right'));
          await t.pumpAndSettle();
          final previous = scroll.offset;
          expect(previous, greaterThan(0));
          expect(arrow('left'), findsOneWidget);
          await click(t, 'Details');
          await click(t, 'Back');
          expect(scroll.offset, previous);
          scroll.jumpTo(scroll.position.maxScrollExtent);
          await t.pumpAndSettle();
          expect(arrow('right'), findsNothing);
          expect(arrow('left'), findsOneWidget);
          scroll.jumpTo(0);
          await t.pumpAndSettle();
          expect(arrow('left'), findsNothing);
          expect(arrow('right'), findsOneWidget);
          await t.pumpWidget(const SizedBox());
        },
      );
    });
  }
}
