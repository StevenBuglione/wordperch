import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/book_route.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/settings/route.dart';
import 'package:wordperch_playground/reader/swiped_page.dart';
import 'package:wordperch_playground/ui/pane_stack.dart';
import 'package:wordperch_playground/ui/swipe_row.dart';
import 'package:wordperch_playground/ui/swipe_rule.dart';

import 'support/android_back.dart';

const _apple = TargetPlatformVariant({TargetPlatform.iOS});
const _android = TargetPlatformVariant({TargetPlatform.android});
const _both = TargetPlatformVariant({
  TargetPlatform.iOS,
  TargetPlatform.android,
});

const _windows = [
  Size(402, 874),
  Size(874, 402),
  Size(834, 1194),
  Size(1194, 834),
];

enum _Kind {
  page,
  slide,
  book,
  preference;

  Future<void> open(BuildContext context, Widget child) {
    final still = MediaQuery.disableAnimationsOf(context);
    final pages = Navigator.of(context);
    return switch (this) {
      page => showPage<void>(context, child),
      slide => pages.push(SwipedRoute(still: still, builder: (_) => child)),
      book => pages.push(
        BookRoute(
          settings: const RouteSettings(),
          reduced: still,
          builder: (_) => child,
        ),
      ),
      preference => pages.push(
        SettingsDetail(reduced: still, sheet: false, builder: (_) => child),
      ),
    };
  }
}

class _Desk {
  _Desk(this.tester, this.window) {
    addTearDown(shelf.dispose);
  }
  final WidgetTester tester;
  final Size window;
  final routes = ReaderNavigation(null);
  final shelf = ScrollController();
  late final back = AndroidBack(tester);
  int cards = 0;

  static final front = find.byKey(const ValueKey('front'));
  static final top = find.byKey(const ValueKey('top'));

  Future<void> lay({
    bool still = false,
    bool covered = false,
    TextDirection reads = TextDirection.ltr,
  }) async {
    tester.view
      ..physicalSize = window
      ..devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      Builder(
        builder: (context) => MediaQuery(
          data: MediaQueryData.fromView(
            View.of(context),
          ).copyWith(disableAnimations: still),
          child: Directionality(
            textDirection: reads,
            child: MaterialApp(
              navigatorObservers: [routes],
              builder: (_, child) => Directionality(
                textDirection: reads,
                child: TickerMode(enabled: !covered, child: child!),
              ),
              home: const Scaffold(key: ValueKey('front')),
            ),
          ),
        ),
      ),
    );
  }

  Widget page({bool stays = false}) => PopScope(
    canPop: !stays,
    child: Scaffold(
      key: const ValueKey('top'),
      body: ListView(
        controller: shelf,
        scrollDirection: Axis.horizontal,
        children: [
          for (var i = 0; i < 20; i++)
            SizedBox(
              width: 120,
              child: GestureDetector(onTap: () => cards++, child: Text('$i')),
            ),
        ],
      ),
    ),
  );

  Future<void> open(_Kind kind, {bool stays = false}) async {
    unawaited(kind.open(tester.element(front), page(stays: stays)));
    await tester.pumpAndSettle();
    expect(top, findsOneWidget);
  }

  double get left => tester.getTopLeft(top).dx / window.width;

  Future<TestGesture> grab(double share, {double from = 6}) async {
    final finger = await tester.startGesture(Offset(from, window.height / 2));
    const steps = 12;
    await finger.moveBy(const Offset(18.01, 0));
    for (var i = 0; i < steps; i++) {
      await finger.moveBy(
        Offset(window.width * share / steps, 0),
        timeStamp: Duration(milliseconds: 40 * (i + 1)),
      );
      await tester.pump(const Duration(milliseconds: 40));
    }
    await finger.moveBy(
      Offset.zero,
      timeStamp: const Duration(milliseconds: 900),
    );
    await tester.pump(const Duration(milliseconds: 16));
    return finger;
  }
}

const _gestures = FakeViewPadding(left: 24, right: 24);

void main() {
  test('a third of the way or a flick goes back, and a flick back stays', () {
    expect(SwipeRule.goes(pulled: .32, speed: 0), isFalse);
    expect(SwipeRule.goes(pulled: .34, speed: 0), isTrue);
    expect(SwipeRule.goes(pulled: .05, speed: 1.2), isTrue);
    expect(SwipeRule.goes(pulled: .9, speed: -1.2), isFalse);
  });

  for (final window in _windows) {
    for (final kind in _Kind.values) {
      group('${kind.name} in $window', () {
        testWidgets('follows the finger over the page below, then stays or '
            'goes', (tester) async {
          final desk = _Desk(tester, window);
          await desk.lay();
          await desk.open(kind);

          final short = await desk.grab(.28);
          expect(_Desk.front, findsOneWidget);
          if (kind != _Kind.book) expect(desk.left, closeTo(.28, .01));
          await short.up();
          await tester.pumpAndSettle();
          expect(_Desk.top, findsOneWidget);
          expect(desk.left, 0);
          expect(_Desk.front, findsNothing);

          final far = await desk.grab(.4);
          await far.up();
          await tester.pumpAndSettle();
          expect(_Desk.top, findsNothing);
          expect(_Desk.front, findsOneWidget);
          expect(
            Navigator.of(tester.element(_Desk.front)).userGestureInProgress,
            isFalse,
          );
        }, variant: _both);

        testWidgets('goes with a flick', (tester) async {
          final desk = _Desk(tester, window);
          await desk.lay();
          await desk.open(kind);
          await tester.flingFrom(
            Offset(6, window.height / 2),
            Offset(window.width * .15, 0),
            window.width * 1.6,
          );
          await tester.pumpAndSettle();
          expect(_Desk.top, findsNothing);
        }, variant: _both);

        testWidgets("follows Android's own Back without a jump", (
          tester,
        ) async {
          final desk = _Desk(tester, window);
          await desk.lay();
          await desk.open(kind);

          expect(await desk.back.start(), isTrue);
          await desk.back.pull(.3);
          expect(_Desk.front, findsOneWidget);
          if (kind != _Kind.book) expect(desk.left, closeTo(.3, .001));
          await desk.back.cancel();
          await tester.pumpAndSettle();
          expect(desk.left, 0);

          expect(await desk.back.start(right: true), isTrue);
          await desk.back.pull(.3);
          final held = tester.getTopLeft(_Desk.top).dx;
          await desk.back.commit();
          await tester.pump(const Duration(milliseconds: 16));
          if (kind != _Kind.book) {
            expect(tester.getTopLeft(_Desk.top).dx, greaterThanOrEqualTo(held));
          }
          await tester.pumpAndSettle();
          expect(_Desk.top, findsNothing);
          expect(
            Navigator.of(tester.element(_Desk.front)).userGestureInProgress,
            isFalse,
          );
        }, variant: _android);

        testWidgets('goes back at once without moving when motion is reduced', (
          tester,
        ) async {
          final desk = _Desk(tester, window);
          await desk.lay(still: true);
          await desk.open(kind);
          final finger = await desk.grab(.5);
          expect(desk.left, 0);
          await finger.up();
          await tester.pump();
          await tester.pump();
          expect(_Desk.top, findsNothing);
          expect(tester.hasRunningAnimations, isFalse);
        }, variant: _both);
      });
    }
  }

  testWidgets('a shelf scrolls and a tap at the edge still counts', (
    tester,
  ) async {
    final desk = _Desk(tester, _windows.first);
    await desk.lay();
    await desk.open(_Kind.page);
    desk.shelf.jumpTo(600);
    final finger = await desk.grab(.5, from: SwipeRule.edge + 1);
    expect(desk.shelf.offset, lessThan(500));
    expect(desk.left, 0);
    await finger.up();
    await tester.pumpAndSettle();
    expect(_Desk.top, findsOneWidget);
    desk.shelf.jumpTo(0);
    await tester.pump();
    await tester.tapAt(const Offset(8, 8));
    expect(desk.cards, 1);
  }, variant: _both);

  testWidgets('a row opens and closes without moving its page', (tester) async {
    final desk = _Desk(tester, _windows.first);
    final opened = ValueNotifier<Object?>(null);
    addTearDown(opened.dispose);
    await desk.lay();
    unawaited(
      _Kind.slide.open(
        tester.element(_Desk.front),
        Scaffold(
          key: const ValueKey('top'),
          body: Center(
            child: SwipeRow(
              opened: opened,
              actions: [
                (
                  label: 'Delete',
                  icon: Icons.delete_outline,
                  color: const Color(0xffff3b30),
                  run: () {},
                ),
              ],
              child: const ColoredBox(
                color: Color(0xff808080),
                child: SizedBox(height: 80, width: double.infinity),
              ),
            ),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    Future<void> pull(double from, double by) async {
      await tester.timedDragFrom(
        Offset(from, 437),
        Offset(by, 0),
        const Duration(milliseconds: 500),
      );
      await tester.pumpAndSettle();
    }

    await pull(300, -90);
    expect(opened.value, isNotNull);
    expect(desk.left, 0);
    await pull(60, 200);
    expect(opened.value, isNull);
    expect(_Desk.top, findsOneWidget);
    expect(desk.left, 0);
    await pull(300, -90);
    expect(opened.value, isNotNull);
    await pull(6, 260);
    expect(_Desk.top, findsNothing);
  }, variant: _both);

  testWidgets('the edge is on the right where words run that way', (
    tester,
  ) async {
    final desk = _Desk(tester, _windows.first);
    await desk.lay(reads: TextDirection.rtl);
    await desk.open(_Kind.slide);
    await tester.flingFrom(
      Offset(_windows.first.width - 6, 400),
      const Offset(-90, 0),
      900,
    );
    await tester.pumpAndSettle();
    expect(_Desk.top, findsNothing);
  }, variant: _apple);

  for (final (name, stays, covered) in const [
    ('a page that asks before it closes', true, false),
    ('a page behind the lock', false, true),
  ]) {
    testWidgets('$name does not follow', (tester) async {
      final desk = _Desk(tester, _windows.first);
      await desk.lay();
      await desk.open(_Kind.page, stays: stays);
      if (covered) await desk.lay(covered: true);
      expect(await desk.back.start(), isFalse);
      final finger = await desk.grab(.6);
      expect(desk.left, 0);
      await finger.up();
      await tester.pumpAndSettle();
      expect(_Desk.top, findsOneWidget);
    }, variant: _android);
  }

  testWidgets('a call over the page is what Back closes', (tester) async {
    final desk = _Desk(tester, _windows.first);
    await desk.lay();
    await desk.open(_Kind.page);
    desk.routes.cover(() {});
    expect(await desk.back.start(), isFalse);
    desk.routes.cover(null);
    expect(await desk.back.start(), isTrue);
    await desk.back.cancel();
    await tester.pumpAndSettle();
  }, variant: _android);

  testWidgets('a sheet closes before the page below it', (tester) async {
    final desk = _Desk(tester, _windows.first);
    await desk.lay();
    await desk.open(_Kind.page);
    unawaited(
      showPanel<void>(tester.element(find.text('0')), const Text('sheet')),
    );
    await tester.pumpAndSettle();
    expect(await desk.back.start(), isFalse);
    expect(desk.left, 0);
    await desk.back.commit();
    await tester.pumpAndSettle();
    expect(find.text('sheet'), findsNothing);
    expect(_Desk.top, findsOneWidget);
    expect(await desk.back.start(), isTrue);
    await desk.back.commit();
    await tester.pumpAndSettle();
    expect(_Desk.top, findsNothing);
  }, variant: _android);

  testWidgets('the Back button takes one step without the swipe', (
    tester,
  ) async {
    final desk = _Desk(tester, _windows.first);
    await desk.lay();
    await desk.open(_Kind.page);
    expect(await desk.back.button(), isFalse);
    await desk.back.commit();
    await tester.pumpAndSettle();
    expect(_Desk.top, findsNothing);
    expect(_Desk.front, findsOneWidget);
  }, variant: _android);

  testWidgets('a page opened during the swipe keeps the one below open', (
    tester,
  ) async {
    final desk = _Desk(tester, _windows.first);
    await desk.lay();
    await desk.open(_Kind.slide);
    final finger = await desk.grab(.5);
    unawaited(
      Navigator.of(tester.element(_Desk.top)).push(
        SwipedRoute<void>(still: false, builder: (_) => const Text('next')),
      ),
    );
    await tester.pump(const Duration(milliseconds: 50));
    await finger.up();
    await tester.pumpAndSettle();
    expect(find.text('next'), findsOneWidget);
    Navigator.of(tester.element(find.text('next'))).pop();
    await tester.pumpAndSettle();
    expect(_Desk.top, findsOneWidget);
    expect(desk.left, 0);
  }, variant: _apple);

  Future<void> held(
    WidgetTester tester,
    AndroidBack back, {
    required bool commits,
    required bool late,
  }) async {
    final finger = await tester.startGesture(const Offset(3, 437));
    for (var i = 0; i < 4; i++) {
      await finger.moveBy(const Offset(12, 0));
      await tester.pump(const Duration(milliseconds: 16));
    }
    if (!late) await finger.cancel();
    await tester.pump(const Duration(milliseconds: 16));
    expect(await back.start(), isTrue);
    if (late) await finger.cancel();
    await tester.pump(const Duration(milliseconds: 16));
    await back.pull(.4);
    await tester.pump(const Duration(milliseconds: 400));
    expect(tester.getTopLeft(_Desk.top).dx, closeTo(402 * .4, 1));
    commits ? await back.commit() : await back.cancel();
    await tester.pumpAndSettle();
    expect(_Desk.top, commits ? findsNothing : findsOneWidget);
    if (!commits) expect(tester.getTopLeft(_Desk.top).dx, 0);
  }

  for (final late in const [true, false]) {
    for (final commits in const [true, false]) {
      final name =
          '${commits ? 'goes' : 'stays'}, its touch taken '
          '${late ? 'after' : 'before'} the swipe begins';
      testWidgets('a page follows a real finger on Android and $name', (
        tester,
      ) async {
        final desk = _Desk(tester, _windows.first);
        tester.view.systemGestureInsets = _gestures;
        await desk.lay();
        await desk.open(_Kind.slide);
        await held(tester, desk.back, commits: commits, late: late);
      }, variant: _android);

      testWidgets('a tab’s step follows a real finger on Android and $name', (
        tester,
      ) async {
        tester.view
          ..physicalSize = _windows.first
          ..devicePixelRatio = 1
          ..systemGestureInsets = _gestures;
        addTearDown(tester.view.reset);
        var deep = true;
        await tester.pumpWidget(
          MaterialApp(
            home: StatefulBuilder(
              builder: (_, set) => PaneStack(
                [
                  const Pane(ValueKey('list'), Text('list')),
                  if (deep)
                    const Pane(
                      ValueKey('chat'),
                      ColoredBox(
                        key: ValueKey('top'),
                        color: Color(0xff000000),
                      ),
                    ),
                ],
                backs: () => true,
                leave: () => set(() => deep = false),
              ),
            ),
          ),
        );
        await tester.pumpAndSettle();
        await held(tester, AndroidBack(tester), commits: commits, late: late);
      }, variant: _android);
    }
  }

  for (final (name, commits) in const [('goes', true), ('stays', false)]) {
    testWidgets('a step inside a tab follows Back and $name', (tester) async {
      tester.view
        ..physicalSize = _windows.first
        ..devicePixelRatio = 1;
      addTearDown(tester.view.reset);
      final back = AndroidBack(tester);
      var deep = true, backs = false, left = 0;
      await tester.pumpWidget(
        MaterialApp(
          home: StatefulBuilder(
            builder: (_, set) => PaneStack(
              [
                const Pane(ValueKey('list'), Text('list')),
                if (deep)
                  const Pane(
                    ValueKey('chat'),
                    ColoredBox(key: ValueKey('top'), color: Color(0xff000000)),
                  ),
              ],
              backs: () => backs,
              leave: () => set(() {
                deep = false;
                left++;
              }),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(await back.button(), isFalse);
      expect(await back.start(), isFalse);
      backs = true;
      expect(await back.start(), isTrue);
      await back.pull(.4);
      expect(tester.getTopLeft(_Desk.top).dx, closeTo(402 * .4, 1));
      commits ? await back.commit() : await back.cancel();
      await tester.pump(const Duration(milliseconds: 16));
      if (commits) {
        expect(tester.getTopLeft(_Desk.top).dx, greaterThanOrEqualTo(160));
      }
      await tester.pumpAndSettle();
      expect(left, commits ? 1 : 0);
      expect(_Desk.top, commits ? findsNothing : findsOneWidget);
      if (!commits) expect(tester.getTopLeft(_Desk.top).dx, 0);
    }, variant: _android);
  }
}
