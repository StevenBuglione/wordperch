import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/phone_book_panel.dart';
import 'package:wordperch_playground/ui/glass_ink.dart';
import 'package:wordperch_playground/ui/glass_pane.dart';
import 'package:wordperch_playground/ui/growing_glass.dart';
import 'package:wordperch_playground/ui/motion.dart';
import 'package:wordperch_playground/ui/press.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> menu(
    WidgetTester tester,
    Future<void> Function(
      PhoneTour tour,
      Rect Function() glass,
      List<Object?> taps,
    )
    look,
  ) async {
    final taps = <Object?>[];
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      SystemChannels.platform,
      (call) async {
        if (call.method.startsWith('Haptic')) taps.add(call.arguments);
        return null;
      },
    );
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      await tour.allBooks();
      Rect glass() {
        final found = find.byType(GrowingGlass);
        final shape = tester.widget<GrowingGlass>(found).shape;
        return shape(
          tester.getSize(found),
        ).outerRect.shift(tester.getTopLeft(found));
      }

      final button = find
          .bySemanticsLabel(RegExp('^More filters'))
          .hitTestable()
          .first;
      taps.clear();
      await tester.tap(button);
      await tester.pump();
      await tester.pump();
      await look(tour, glass, taps);
    });
  }

  testWidgets('the drop has been drawn before the first menu opens', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      await tester.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 400)),
      );
      expect(dropInk.value, isNotNull);
      expect(find.byType(GrowingGlass), findsNothing);
    });
  });

  testWidgets('a menu grows from its button to fit its choices', (
    tester,
  ) async {
    await menu(tester, (tour, glass, taps) async {
      final from = glass();
      expect(from.longestSide, lessThan(120));
      expect(from.top, lessThan(110));
      await tour.settle();
      final open = glass();
      expect(open.width, greaterThan(from.width));
      final first = tester.getRect(find.text('All').hitTestable().last);
      final last = tester.getRect(find.text('Author').hitTestable().last);
      expect(first.top - open.top, inInclusiveRange(8, 40));
      expect(open.bottom - last.bottom, inInclusiveRange(8, 40));
      expect(taps, ['HapticFeedbackType.mediumImpact']);
      await tester.tap(find.text('Title').hitTestable());
      await tour.settle();
      expect(find.byType(GrowingGlass), findsNothing);
    });
  });

  testWidgets('the words are copied only while they can be seen', (
    tester,
  ) async {
    await menu(tester, (tour, glass, taps) async {
      final sheet = tester
          .widget<SnapshotWidget>(
            find.descendant(
              of: find.byType(GrowingGlass),
              matching: find.byType(SnapshotWidget),
            ),
          )
          .controller;
      expect(sheet.allowSnapshotting, isFalse);
      await tester.pump(const Duration(milliseconds: 20));
      expect(sheet.allowSnapshotting, isFalse);
      await tester.pump(const Duration(milliseconds: 50));
      expect(sheet.allowSnapshotting, isTrue);
      await tour.settle();
      expect(sheet.allowSnapshotting, isFalse);
      await tester.tapAt(const Offset(40, 700));
      await tester.pump();
      expect(sheet.allowSnapshotting, isTrue);
      await tester.pump(const Duration(milliseconds: 470));
      expect(sheet.allowSnapshotting, isFalse);
      expect(find.byType(GrowingGlass), findsOneWidget);
    });
  });

  testWidgets('a slow first frame never copies the menu before its words', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      await tour.allBooks();
      await tester.tap(
        find.bySemanticsLabel(RegExp('^More filters')).hitTestable().first,
      );
      await tester.pump();
      final sheet = find.descendant(
        of: find.byType(GrowingGlass),
        matching: find.byType(SnapshotWidget),
      );
      final copied = <bool>[];
      for (final late in [120, 16, 16]) {
        await tester.pump(Duration(milliseconds: late));
        final copies = tester
            .widget<SnapshotWidget>(sheet)
            .controller
            .allowSnapshotting;
        if (copies) expect(find.text('Author'), findsOneWidget);
        copied.add(copies);
      }
      expect(copied.last, isTrue);
      await tour.settle();
    });
  });

  testWidgets('one frame longer than the opening still brings the words', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      await tour.allBooks();
      await tester.tap(
        find.bySemanticsLabel(RegExp('^More filters')).hitTestable().first,
      );
      await tester.pump();
      await tester.pump(const Duration(seconds: 2));
      await tester.pump();
      expect(find.text('Author').hitTestable(), findsOneWidget);
      await tour.settle();
    });
  });

  testWidgets('the choices are built after a light frame', (tester) async {
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      await tour.allBooks();
      final button = find
          .bySemanticsLabel(RegExp('^More filters'))
          .hitTestable()
          .first;
      final place = tester.getRect(button);
      await tester.tap(button);
      await tester.pump();
      final menu = find.byType(GrowingGlass);
      Rect glass() => tester
          .widget<GrowingGlass>(menu)
          .shape(tester.getSize(menu))
          .outerRect
          .shift(tester.getTopLeft(menu));
      for (final built in [findsNothing, findsNothing, findsOneWidget]) {
        expect(glass(), rectMoreOrLessEquals(place, epsilon: .01));
        expect(find.text('Author'), built);
        await tester.pump();
      }
      await tour.settle();
    });
  });

  Finder filters() => find.bySemanticsLabel(RegExp('^More filters'));

  testWidgets('a very fast second tap closes the menu or does nothing', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      await tour.allBooks();
      final place = tester.getCenter(filters().hitTestable().first);
      await tester.tapAt(place);
      await tester.pump();
      await tester.tapAt(place);
      await tour.settle();
      expect(find.byType(GrowingGlass), findsOneWidget);
      await tester.tap(find.text('Title').hitTestable());
      await tour.settle();
      expect(find.byType(GrowingGlass), findsNothing);

      await tester.tapAt(place);
      await tester.pump();
      await tester.tapAt(const Offset(40, 700));
      await tour.settle();
      expect(find.byType(GrowingGlass), findsNothing);
      await tester.tapAt(place);
      await tour.settle();
      expect(find.text('Author').hitTestable(), findsWidgets);
    });
  });

  testWidgets('the keyboard reaches the first choice at once', (tester) async {
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      await tour.allBooks();
      await tester.tapAt(tester.getCenter(filters().hitTestable().first));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 16));
      await tester.pump(const Duration(milliseconds: 16));
      await tester.sendKeyEvent(LogicalKeyboardKey.tab);
      await tour.settle();
      final focused = FocusManager.instance.primaryFocus!.context!;
      expect(
        focused.findAncestorWidgetOfExactType<Press>()!.name,
        tester
            .widgetList<Press>(
              find.descendant(
                of: find.byType(GrowingGlass),
                matching: find.byType(Press),
              ),
            )
            .first
            .name,
      );
      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await tour.settle();
      expect(find.byType(GrowingGlass), findsNothing);
    });
  });

  testWidgets('the choices are announced once the menu rests', (tester) async {
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      await tour.allBooks();
      await tester.tapAt(tester.getCenter(filters().hitTestable().first));
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 16));
      for (var at = 0; at < 440; at += 40) {
        await tester.pump(const Duration(milliseconds: 40));
        expect(find.text('Author'), findsOneWidget);
        expect(find.bySemanticsLabel('Author'), findsNothing);
      }
      await tour.settle();
      expect(find.bySemanticsLabel('Author'), findsOneWidget);
    });
  });

  testWidgets('a screen reader finds every choice in the first frame', (
    tester,
  ) async {
    tester.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(accessibleNavigation: true);
    addTearDown(tester.platformDispatcher.clearAccessibilityFeaturesTestValue);
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      await tour.allBooks();
      await tester.tapAt(tester.getCenter(filters().hitTestable().first));
      await tester.pump();
      List<String> spoken() => [
        for (final node in tester.semantics.simulatedAccessibilityTraversal())
          if (node.label.isNotEmpty) node.label,
      ];
      final first = spoken();
      expect(first.where((label) => label == 'Author'), hasLength(1));
      await tour.settle();
      expect(spoken(), first);
    });
  });

  testWidgets('a button turns into its menu and comes back', (tester) async {
    await menu(tester, (tour, glass, taps) async {
      final button = glass();
      double left() {
        final found = find
            .byType(GlassPane)
            .evaluate()
            .where(
              (pane) =>
                  tester.getRect(find.byElementPredicate((e) => e == pane)) ==
                  button,
            );
        return (found.first.widget as GlassPane).presence!();
      }

      await tour.settle();
      final open = glass();
      expect(open.top, closeTo(button.top, 1));
      expect(open.right, closeTo(button.right, 1));
      expect(left(), 0);
      expect(
        ModalRoute.of(tester.element(find.byType(GrowingGlass)))!.barrierColor,
        Colors.transparent,
      );
      await tester.tapAt(const Offset(40, 700));
      await tour.settle();
      expect(left(), 1);

      await tester.tap(
        find.bySemanticsLabel(RegExp('^More filters')).hitTestable().first,
      );
      await tour.settle();
      expect(left(), 0);
      final route = ModalRoute.of(tester.element(find.byType(GrowingGlass)))!;
      route.navigator!.removeRoute(route);
      await tour.settle();
      expect(left(), 1);
    });
  });

  testWidgets('joined buttons turn into the menu together', (tester) async {
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      await tour.visit(['book', 'test']);
      final pill = tester.getRect(find.byType(PhoneBookTools));
      await tour.tap('Book actions');
      final open = tester.getRect(find.byType(GrowingGlass));
      expect(open.top, closeTo(pill.top, 1));
      expect(open.right, closeTo(pill.right, 1));
    });
  });

  testWidgets('the model list opens as every other menu', (tester) async {
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      await tour.steps(['Chats']);
      final name = find.text('Opus 5.6').hitTestable().first;
      final title = tester.getRect(name);
      await tester.tap(name);
      await tester.pump();
      await tester.pump();
      final list = find.byType(GrowingGlass);
      final shape = tester.widget<GrowingGlass>(list).shape;
      Rect glass() =>
          shape(tester.getSize(list)).outerRect.shift(tester.getTopLeft(list));
      expect(glass().width, lessThan(132));
      expect(glass().height, lessThan(64));
      expect((glass().center - title.center).distance, lessThan(12));
      await tour.settle();
      expect(glass().width, closeTo(362, .01));
      expect(glass().top, greaterThan(title.bottom));
      expect(
        ModalRoute.of(tester.element(list))!.barrierColor,
        Colors.transparent,
      );
      await tester.tapAt(const Offset(200, 850));
      await tour.settle();
      expect(list, findsNothing);
    });
  });

  testWidgets('with Reduce Motion a menu appears in its place', (tester) async {
    tester.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(reduceMotion: true);
    addTearDown(tester.platformDispatcher.clearAccessibilityFeaturesTestValue);
    await menu(tester, (tour, glass, taps) async {
      final from = glass();
      final menu = find.byType(GrowingGlass);
      final pane = tester.widget<GlassPane>(
        find.descendant(of: menu, matching: find.byType(GlassPane)).first,
      );
      final words = find
          .descendant(of: menu, matching: find.byType(FadeTransition))
          .first;
      double shown() => tester.widget<FadeTransition>(words).opacity.value;
      await tester.pump(crossfade ~/ 2);
      expect(shown(), closeTo(.5, .1));
      expect(pane.presence!(), shown());
      expect(glass(), from);
      expect(
        tester
            .widget<SnapshotWidget>(
              find.descendant(of: menu, matching: find.byType(SnapshotWidget)),
            )
            .controller
            .allowSnapshotting,
        isFalse,
      );
      await tour.settle();
      expect(shown(), 1);
      expect(glass(), from);
      await tester.tapAt(const Offset(40, 700));
      await tester.pump();
      await tester.pump(crossfade ~/ 2);
      expect(shown(), closeTo(.5, .1));
      expect(glass(), from);
      await tour.settle();
      expect(menu, findsNothing);
    });
  });
}
