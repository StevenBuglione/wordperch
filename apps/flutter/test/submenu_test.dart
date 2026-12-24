import 'package:flutter/gestures.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/actions.dart' show circle;
import 'package:wordperch_playground/ui/glass_menu.dart';
import 'package:wordperch_playground/ui/growing_glass.dart';
import 'package:wordperch_playground/ui/menu_hold.dart';
import 'package:wordperch_playground/ui/tones.dart';

import 'support/phone_tour.dart';

const _button = Offset(38, 122), _outside = Offset(330, 780);
const _frame = Duration(milliseconds: 8);

void main() {
  setUpAll(PhoneTour.loadFonts);

  final happened = <String>[];

  Widget page({required bool still, required double words}) => MaterialApp(
    builder: (context, child) => MediaQuery(
      data: MediaQuery.of(context).copyWith(
        disableAnimations: still,
        textScaler: TextScaler.linear(words),
      ),
      child: child!,
    ),
    home: ToneScope(
      Tones.phoneDark,
      child: Material(
        child: Align(
          alignment: Alignment.topLeft,
          child: Padding(
            padding: const EdgeInsets.fromLTRB(16, 100, 0, 0),
            child: Builder(
              builder: (context) => circle('More', Icons.more_horiz, () async {
                final picked = await showGlassMenu<String>(
                  context,
                  dismiss: 'Dismiss',
                  origin: AlignmentDirectional.topStart,
                  items: [
                    const GlassMenuItem('title', 'Title', Icons.book),
                    GlassMenuItem.submenu(
                      'Sort by',
                      Icons.sort,
                      const [
                        GlassMenuItem('newest', 'Newest', Icons.book),
                        GlassMenuItem('oldest', 'Oldest', Icons.book),
                        GlassMenuItem('longest', 'Longest', Icons.book),
                      ],
                      onEnter: () => happened.add('enter'),
                      onExit: () => happened.add('exit'),
                    ),
                    const GlassMenuItem('share', 'Share', Icons.book),
                  ],
                );
                happened.add('picked $picked');
              }, menu: true),
            ),
          ),
        ),
      ),
    ),
  );

  Future<void> menu(
    WidgetTester tester, {
    bool still = false,
    double words = 1,
    Size screen = const Size(402, 874),
  }) async {
    happened.clear();
    tester.view
      ..physicalSize = screen
      ..devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(page(still: still, words: words));
    await tester.pumpAndSettle();
    await tester.tapAt(_button);
    await tester.pumpAndSettle();
  }

  Finder glasses() => find.byType(GrowingGlass);

  Rect seen(WidgetTester tester, int which) {
    final found = glasses().at(which);
    return tester
        .widget<GrowingGlass>(found)
        .shape(tester.getSize(found))
        .outerRect
        .shift(tester.getTopLeft(found));
  }

  Rect row(WidgetTester tester, String name) => tester.getRect(
    find
        .ancestor(of: find.text(name).last, matching: find.byType(MenuChoice))
        .first,
  );

  testWidgets('a submenu grows out of its row while the menu steps back', (
    tester,
  ) async {
    await menu(tester);
    final first = seen(tester, 0), from = row(tester, 'Sort by');
    await tester.tap(find.text('Sort by'));
    await tester.pump();
    await tester.pump();
    expect(seen(tester, 1), rectMoreOrLessEquals(from, epsilon: .5));

    var before = seen(tester, 1).height;
    for (var i = 0; i < 80; i++) {
      await tester.pump(_frame);
      final now = seen(tester, 1).height;
      expect(now, greaterThanOrEqualTo(before - .01));
      expect(now - before, lessThan(24));
      before = now;
    }
    await tester.pumpAndSettle();
    final open = seen(tester, 1);
    expect(open.left, moreOrLessEquals(first.left));
    expect(open.width, moreOrLessEquals(first.width));
    expect(open.top, moreOrLessEquals(from.top - 14));
    expect(open.contains(row(tester, 'Longest').center), isTrue);

    final behind = seen(tester, 0);
    expect(behind.width, moreOrLessEquals(first.width * .97, epsilon: .1));
    expect(behind.left, moreOrLessEquals(first.left, epsilon: 2));
    expect(happened, ['enter']);
  });

  testWidgets('a submenu can be caught both ways without a jump', (
    tester,
  ) async {
    await menu(tester);
    final from = row(tester, 'Sort by').center;
    await tester.tapAt(from);
    await tester.pump();
    for (final frames in [5, 9, 14, 7, 4, 12]) {
      var before = seen(tester, 1);
      for (var i = 0; i < frames; i++) {
        await tester.pump(_frame);
        final now = seen(tester, 1);
        expect((now.bottom - before.bottom).abs(), lessThan(24));
        expect((now.top - before.top).abs(), lessThan(4));
        before = now;
      }
      await tester.tapAt(from);
      await tester.pump();
      expect(seen(tester, 1), rectMoreOrLessEquals(before, epsilon: 1));
    }
    await tester.pumpAndSettle();
    expect(glasses(), findsNWidgets(2));
  });

  testWidgets('the top row and the first menu both go back one step', (
    tester,
  ) async {
    await menu(tester);
    final first = seen(tester, 0);
    for (final back in [
      () => row(tester, 'Sort by').center,
      () => first.topLeft + const Offset(60, 20),
    ]) {
      await tester.tap(find.text('Sort by').first);
      await tester.pumpAndSettle();
      expect(glasses(), findsNWidgets(2));
      await tester.tapAt(back());
      await tester.pumpAndSettle();
      expect(glasses(), findsOneWidget);
      expect(seen(tester, 0), rectMoreOrLessEquals(first, epsilon: .01));
    }
    expect(happened, ['enter', 'exit', 'enter', 'exit']);
  });

  testWidgets('a tap outside closes both menus into the button', (
    tester,
  ) async {
    await menu(tester);
    await tester.tap(find.text('Sort by'));
    await tester.pumpAndSettle();
    var before = seen(tester, 1);
    await tester.tapAt(_outside);
    await tester.pump();
    expect(seen(tester, 1), rectMoreOrLessEquals(before, epsilon: 1));
    for (var i = 0; i < 25; i++) {
      await tester.pump(_frame);
      final now = seen(tester, 1);
      expect((now.bottom - before.bottom).abs(), lessThan(70));
      before = now;
    }
    expect(before.center.dy, lessThan(200));
    await tester.pumpAndSettle();
    expect(glasses(), findsNothing);
    expect(happened, ['enter', 'exit', 'picked null']);
  });

  testWidgets('a pick closes both menus once, however fast the taps are', (
    tester,
  ) async {
    await menu(tester);
    await tester.tap(find.text('Sort by'));
    await tester.pumpAndSettle();
    final at = tester.getCenter(find.text('Oldest'));
    await tester.tapAt(at);
    await tester.tapAt(at);
    await tester.pumpAndSettle();
    expect(happened, ['enter', 'picked oldest']);
  });

  testWidgets('back on the phone leaves the submenu before the menu', (
    tester,
  ) async {
    await menu(tester);
    await tester.tap(find.text('Sort by'));
    await tester.pumpAndSettle();
    await tester.binding.handlePopRoute();
    await tester.pumpAndSettle();
    expect(glasses(), findsOneWidget);
    await tester.binding.handlePopRoute();
    await tester.pumpAndSettle();
    expect(glasses(), findsNothing);
  });

  testWidgets('a finger that rests on the row opens it and slides on', (
    tester,
  ) async {
    await menu(tester);
    await tester.tapAt(_outside);
    await tester.pumpAndSettle();
    happened.clear();
    final finger = await tester.startGesture(_button);
    await tester.pump(kLongPressTimeout);
    await tester.pumpAndSettle();
    await finger.moveTo(tester.getCenter(find.text('Title')));
    await tester.pump();
    await finger.moveTo(tester.getCenter(find.text('Sort by')));
    await tester.pump(const Duration(milliseconds: 500));
    expect(find.text('Newest'), findsNothing);
    await tester.pump(const Duration(milliseconds: 200));
    await tester.pumpAndSettle();
    expect(find.text('Newest'), findsOneWidget);
    await finger.moveTo(tester.getCenter(find.text('Newest')));
    await tester.pump();
    await finger.up();
    await tester.pumpAndSettle();
    expect(happened, ['enter', 'picked newest']);
  });

  testWidgets('a finger that slides through an open menu rests its way in', (
    tester,
  ) async {
    await menu(tester);
    happened.clear();
    final finger = await tester.startGesture(
      tester.getCenter(find.text('Title')),
    );
    await tester.pump(const Duration(milliseconds: 100));
    await finger.moveTo(tester.getCenter(find.text('Sort by')));
    await tester.pump(const Duration(milliseconds: 500));
    expect(find.text('Newest'), findsNothing);
    await tester.pump(const Duration(milliseconds: 200));
    await tester.pumpAndSettle();
    expect(find.text('Newest'), findsOneWidget);
    await finger.moveTo(tester.getCenter(find.text('Newest')));
    await tester.pump();
    await finger.up();
    await tester.pumpAndSettle();
    expect(happened, ['enter', 'picked newest']);
  });

  testWidgets('a finger that only passes the row opens nothing', (
    tester,
  ) async {
    await menu(tester);
    happened.clear();
    final finger = await tester.startGesture(
      tester.getCenter(find.text('Title')),
    );
    await finger.moveTo(tester.getCenter(find.text('Sort by')));
    await tester.pump(const Duration(milliseconds: 400));
    await finger.moveTo(_outside);
    await tester.pump(const Duration(seconds: 1));
    await finger.up();
    await tester.pumpAndSettle();
    expect(find.text('Newest'), findsNothing);
    expect(happened, isEmpty);
  });

  testWidgets('a screen reader meets only the open submenu', (tester) async {
    final spoken = tester.ensureSemantics();
    await menu(tester);
    expect(find.semantics.byLabel('Title'), findsOneWidget);
    await tester.tap(find.text('Sort by'));
    await tester.pumpAndSettle();
    expect(find.semantics.byLabel('Title'), findsNothing);
    expect(find.semantics.byLabel('Newest'), findsOneWidget);
    expect(find.semantics.byLabel('Back'), findsOneWidget);
    spoken.dispose();
  });

  testWidgets('with Reduce Motion a submenu fades in place', (tester) async {
    await menu(tester, still: true);
    final first = seen(tester, 0);
    await tester.tap(find.text('Sort by'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 60));
    final shown = tester.widget<GrowingGlass>(glasses().at(1)).presence!();
    expect(shown, inExclusiveRange(0, 1));
    final place = seen(tester, 1);
    await tester.pumpAndSettle();
    expect(seen(tester, 1), place);
    expect(seen(tester, 0), first);
  });

  testWidgets('a submenu stays on a small screen with very large text', (
    tester,
  ) async {
    const screen = Size(320, 568);
    await menu(tester, words: 3.1, screen: screen);
    await tester.ensureVisible(find.text('Sort by'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Sort by'));
    await tester.pumpAndSettle();
    final open = seen(tester, 1);
    expect((Offset.zero & screen).contains(open.topLeft), isTrue);
    expect((Offset.zero & screen).contains(open.bottomRight), isTrue);
    await tester.ensureVisible(find.text('Longest'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Longest'));
    await tester.pumpAndSettle();
    expect(happened.last, 'picked longest');
  });
}
