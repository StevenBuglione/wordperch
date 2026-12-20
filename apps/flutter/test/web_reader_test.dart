import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/shelf_navigation.dart';
import 'package:wordperch_playground/studio/tablet_review.dart';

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
  testWidgets('The cover stays centered on the same baseline through Details', (
    t,
  ) async {
    await openTablet(t, d: d);
    final art = find.byWidgetPredicate((w) => w is BookCover && w.lifted);
    final home = t.getRect(art.first);
    expect(home.center.dx, closeTo(d.w / 2, 1));
    await click(t, 'Details');
    final details = t.getRect(art.last);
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
    await t.sendKeyEvent(LogicalKeyboardKey.escape);
    await t.pumpAndSettle();
    expect(find.text('Authors'), findsNothing);
    expect(t.getRect(art.first), home);
    await t.pumpWidget(const SizedBox());
  });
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
}
