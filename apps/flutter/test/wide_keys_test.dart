import 'package:flutter/gestures.dart';
import 'package:flutter/semantics.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/corners/corners.dart';
import 'package:wordperch_playground/reader/corners/host.dart';
import 'package:wordperch_playground/reader/corners/place_pill.dart';
import 'package:wordperch_playground/reader/corners/view_button.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/wide/keys.dart';
import 'package:wordperch_playground/ui/press.dart';

import 'support/phone_tour.dart';

final _book = find.byType(PageBody).hitTestable();

void main() {
  testWidgets('shortcuts still work after the page lets go of the focus', (
    tester,
  ) async {
    var found = 0, back = 0;
    await tester.pumpWidget(
      MaterialApp(
        home: WideKeys(
          [
            (
              name: 'Search',
              shown: 'Ctrl F',
              keys: const [
                SingleActivator(LogicalKeyboardKey.keyF, control: true),
              ],
              run: () => found++,
            ),
          ],
          back: () => back++,
          child: const SizedBox(),
        ),
      ),
    );
    await tester.pump();
    Future<void> find() async {
      await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
      await tester.sendKeyEvent(LogicalKeyboardKey.keyF);
      await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    }

    await find();
    expect(found, 1);
    FocusManager.instance.primaryFocus?.unfocus();
    await tester.pump();
    await find();
    expect(found, 2);
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    expect(back, 1);
  });

  testWidgets('a tab is reached by the place of its digit', (tester) async {
    final state = HardwareKeyboard.instance;
    KeyDownEvent digit(PhysicalKeyboardKey key) => KeyDownEvent(
      physicalKey: key,
      logicalKey: LogicalKeyboardKey.exclamation,
      timeStamp: Duration.zero,
    );
    const second = TabKey(1, browser: true);
    expect(second.accepts(digit(PhysicalKeyboardKey.digit2), state), isFalse);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.altLeft);
    expect(second.accepts(digit(PhysicalKeyboardKey.digit2), state), isTrue);
    expect(second.accepts(digit(PhysicalKeyboardKey.digit1), state), isFalse);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.altLeft);
  });

  testWidgets('the right mouse button opens what a long press opens', (
    tester,
  ) async {
    var menus = 0, taps = 0;
    await tester.pumpWidget(
      MaterialApp(
        home: Center(
          child: Press(
            'Book',
            () => taps++,
            const SizedBox.square(dimension: 80),
            onLongPress: () => menus++,
          ),
        ),
      ),
    );
    await tester.tap(find.byType(Press), buttons: kSecondaryButton);
    expect((menus, taps), (1, 0));
    await tester.tap(find.byType(Press));
    expect((menus, taps), (1, 1));
  });

  group('beside the page', () {
    setUpAll(PhoneTour.loadFonts);

    for (final window in const [Size(834, 1194), Size(1194, 834)]) {
      testWidgets('the page keys work with a corner button in use at $window', (
        tester,
      ) async {
        await PhoneTour.run(tester, screen: window, (tour) async {
          await tour.visit(['reader', tour.book.id]);
          await tour.settle(40);
          final standing = find.textContaining(
            RegExp(r'^(About )?\d+ of \d+$'),
          );
          String page() => tester.widget<Text>(standing.first).data!;
          final start = page();
          bool inCorner() =>
              FocusManager.instance.primaryFocus?.context
                  ?.findAncestorWidgetOfExactType<ReadingCorners>() !=
              null;
          for (var n = 0; n < 12 && !inCorner(); n++) {
            await tester.sendKeyEvent(LogicalKeyboardKey.tab);
            await tour.settle(2);
          }
          expect(inCorner(), isTrue);
          for (final (key, moved) in const [
            (LogicalKeyboardKey.pageDown, true),
            (LogicalKeyboardKey.pageUp, false),
            (LogicalKeyboardKey.arrowRight, true),
            (LogicalKeyboardKey.arrowLeft, false),
          ]) {
            await tester.sendKeyEvent(key);
            await tour.settle(20);
            expect(inCorner(), isTrue);
            expect(page() == start, !moved, reason: key.debugName);
          }
        });
      });
    }

    Future<void> reach(WidgetTester tester, PhoneTour tour, String name) async {
      bool there() =>
          FocusManager.instance.primaryFocus?.context
              ?.findAncestorWidgetOfExactType<Press>()
              ?.name ==
          name;
      for (var n = 0; n < 24 && !there(); n++) {
        await tester.sendKeyEvent(LogicalKeyboardKey.tab);
        await tour.settle(2);
      }
      expect(there(), isTrue, reason: name);
    }

    for (final way in ReadingWay.values) {
      testWidgets('Space presses the corner button in use in $way', (
        tester,
      ) async {
        await PhoneTour.run(tester, screen: const Size(1194, 834), (
          tour,
        ) async {
          await tour.visit(['reader', tour.book.id]);
          await tour.settle(40);
          final r = tester.widget<CornersHost>(find.byType(CornersHost)).r;
          if (way != ReadingWay.page) {
            tester
                .widget<ReadingCorners>(find.byType(ReadingCorners).first)
                .choose(way);
            await tour.settle(40);
          }
          expect(find.byType(ReadingCorners), findsOneWidget);
          final at = r.offset;
          Future<void> space() async {
            await tester.sendKeyEvent(LogicalKeyboardKey.space);
            await tour.settle(30);
            expect(r.offset, at);
            expect(r.playing, isFalse);
          }

          await reach(tester, tour, 'Add bookmark');
          await space();
          await reach(tester, tour, 'Remove bookmark');
          await space();
          await reach(tester, tour, 'More');
          await space();
          expect(find.text('Contents'), findsOneWidget);
          for (final key in const [
            LogicalKeyboardKey.arrowRight,
            LogicalKeyboardKey.arrowDown,
            LogicalKeyboardKey.pageDown,
          ]) {
            await tester.sendKeyEvent(key);
            await tour.settle(10);
            expect(r.offset, at, reason: key.debugName);
          }
          await tester.sendKeyEvent(LogicalKeyboardKey.escape);
          await tour.settle(30);
          expect(find.text('Contents'), findsNothing);
          await reach(tester, tour, 'Close book');
          await space();
          expect(find.byType(ReadingCorners), findsNothing);
        });
      });
    }

    for (final screen in const [Size(874, 402), Size(402, 874)]) {
      testWidgets('Escape leaves the page over a book at '
          '${screen.width} by ${screen.height}', (tester) async {
        await PhoneTour.run(tester, screen: screen, (tour) async {
          await tour.visit(['reader', tour.book.id]);
          await tour.settle(40);
          expect(_book, findsOneWidget);
          await tour.steps(['More', 'Ask']);
          await tour.settle(40);
          expect(_book, findsNothing);
          await tester.sendKeyEvent(LogicalKeyboardKey.escape);
          await tour.settle(40);
          expect(_book, findsOneWidget);
        });
      });
    }

    testWidgets('after Focus is chosen, Space starts and stops it', (
      tester,
    ) async {
      await PhoneTour.run(tester, screen: const Size(1194, 834), (tour) async {
        await tour.visit(['reader', tour.book.id]);
        await tour.settle(40);
        final r = tester.widget<CornersHost>(find.byType(CornersHost)).r;
        Future<void> press(String name) async {
          final button = find.semantics.byLabel(name);
          tester.semantics.performAction(button, SemanticsAction.focus);
          await tour.settle(2);
          tester.semantics.tap(button);
          await tour.settle(40);
        }

        await press('Reading mode');
        await press('Focus');
        expect(r.focus, isTrue);
        for (final reads in [true, false]) {
          await tester.sendKeyEvent(LogicalKeyboardKey.space);
          await tour.settle(6);
          expect(r.playing, reads);
        }
      });
    });

    for (final (name, part) in const [
      ('view button', ViewButton),
      ('place pill', PlacePill),
    ]) {
      testWidgets('the keys belong to the $name while it is open', (
        tester,
      ) async {
        await PhoneTour.run(tester, screen: const Size(1194, 834), (
          tour,
        ) async {
          await tour.visit(['reader', tour.book.id]);
          await tour.settle(40);
          final r = tester.widget<CornersHost>(find.byType(CornersHost)).r;
          final at = r.offset;
          bool there() {
            var found = false;
            FocusManager.instance.primaryFocus?.context?.visitAncestorElements((
              e,
            ) {
              found = e.widget.runtimeType == part;
              return !found;
            });
            return found;
          }

          for (var n = 0; n < 24 && !there(); n++) {
            await tester.sendKeyEvent(LogicalKeyboardKey.tab);
            await tour.settle(2);
          }
          expect(there(), isTrue);
          final route = ModalRoute.of(
            tester.element(find.byType(ReadingCorners)),
          )!;
          bool open() => r.openOver.any || !route.isCurrent;
          expect(open(), isFalse);
          await tester.sendKeyEvent(LogicalKeyboardKey.space);
          await tour.settle(30);
          expect(r.offset, at);
          expect(open(), isTrue);
          for (final key in const [
            LogicalKeyboardKey.arrowRight,
            LogicalKeyboardKey.pageDown,
          ]) {
            await tester.sendKeyEvent(key);
            await tour.settle(10);
            expect(r.offset, at, reason: key.debugName);
          }
          await tester.sendKeyEvent(LogicalKeyboardKey.escape);
          await tour.settle(40);
          expect(open(), isFalse);
          expect(find.byType(ReadingCorners), findsOneWidget);
          await tester.sendKeyEvent(LogicalKeyboardKey.pageDown);
          await tour.settle(20);
          expect(r.offset, greaterThan(at));
        });
      });
    }
  });
}
