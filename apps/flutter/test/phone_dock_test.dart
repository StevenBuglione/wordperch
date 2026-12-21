import 'package:flutter/gestures.dart' show PointerScrollEvent;
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/kit.dart';
import 'package:wordperch_playground/reader/destinations.dart';
import 'package:wordperch_playground/reader/mini_player.dart';
import 'package:wordperch_playground/reader/phone_bar.dart';
import 'package:wordperch_playground/reader/resume_strip.dart';
import 'package:wordperch_playground/ui/navigation_mark.dart';
import 'package:wordperch_playground/ui/phone_tab_glass.dart';

import 'library_test.dart' show click;
import 'phone_playback_path_test.dart' show openPhone;
import 'review_test.dart' show button;

void main() {
  void phone(WidgetTester t) {
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = const Size(402, 874);
    addTearDown(t.view.reset);
  }

  testWidgets('A retired glass surface ignores the rest of a held pointer', (
    t,
  ) async {
    phone(t);
    for (final cancel in [true, false]) {
      await t.pumpWidget(
        _surface(const GlassSurface(child: SizedBox(height: 44))),
      );
      final touch = await t.startGesture(
        t.getCenter(find.byType(GlassSurface)),
      );
      await t.pumpWidget(_surface(const SizedBox.shrink()));
      await touch.moveBy(const Offset(0, -120));
      if (cancel) {
        await touch.cancel();
      } else {
        await touch.up();
      }
      expect(t.takeException(), isNull);
    }
  });

  testWidgets('Phone glass respects solid and increased contrast', (t) async {
    phone(t);
    for (final solid in [false, true]) {
      for (final contrast in [false, true]) {
        await t.pumpWidget(
          _surface(
            AccessScope(
              solid: solid,
              boldRing: false,
              platformMotion: false,
              child: MediaQuery(
                data: MediaQueryData(highContrast: contrast),
                child: const GlassSurface(child: SizedBox(height: 44)),
              ),
            ),
          ),
        );
        expect(
          find.byType(BackdropFilter),
          solid || contrast ? findsNothing : findsOneWidget,
        );
      }
    }
  });

  Future<void> wheel(WidgetTester t, double pixels) async {
    await t.sendEventToBinding(
      PointerScrollEvent(
        position: const Offset(155, 460),
        scrollDelta: Offset(0, pixels),
      ),
    );
    await t.pump();
  }

  testWidgets(
    'Wheel input folds Now Reading in place and reverses mid-flight',
    (t) async {
      await openPhone(t);
      final pill = find.byType(ResumeStrip);
      final origin = t.getRect(pill);
      double progress() => t.widget<ResumeStrip>(pill).collapse;
      final shelf = find.byKey(const PageStorageKey('discovery'));
      final view = find
          .descendant(of: shelf, matching: find.byType(Scrollable))
          .first;
      final position = t.state<ScrollableState>(view).position;
      position.jumpTo(130);
      await t.pumpAndSettle();
      expect(progress(), 0);
      position.jumpTo(0);
      await t.pumpAndSettle();
      await wheel(t, 12);
      await t.pumpAndSettle();
      expect(progress(), 0);
      await wheel(t, 160);
      await t.pump(const Duration(milliseconds: 150));
      expect(progress(), inExclusiveRange(0, 1));
      expect(t.getRect(pill).width, lessThan(origin.width));
      expect(t.getRect(pill).top, greaterThan(origin.top));
      await wheel(t, -50);
      await t.pumpAndSettle();
      expect(t.getRect(pill), origin);
      await wheel(t, 130);
      await t.pumpAndSettle();
      expect(progress(), 1);
      expect(t.getCenter(pill).dx, closeTo(201, 1));
      expect(
        t.getCenter(pill).dy,
        closeTo(t.getCenter(button('Search')).dy, 1),
      );
      expect(button('Navigation').hitTestable(), findsOneWidget);
      await wheel(t, -140);
      await t.pumpAndSettle();
      expect(t.getRect(pill), origin);
      expect(button('Home').hitTestable(), findsOneWidget);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  testWidgets('Wheel scrolling on Details moves the same listening session', (
    t,
  ) async {
    await openPhone(t);
    await click(t, 'Details');
    await click(t, 'Listen');
    await click(t, 'Minimize');
    MiniPlayer player() => t.widget<MiniPlayer>(find.byType(MiniPlayer));
    final session = player().item.player;
    await wheel(t, 155);
    await t.pumpAndSettle();
    expect(player().compact, isTrue);
    expect(player().item.player, same(session));
    await wheel(t, -120);
    await t.pumpAndSettle();
    expect(player().compact, isFalse);
    expect(player().item.player, same(session));
    await t.pumpWidget(const SizedBox.shrink());
  });

  testWidgets('Details folds on drag and restores the same session in place', (
    t,
  ) async {
    await openPhone(t);
    await click(t, 'Details');
    await click(t, 'Listen');
    await click(t, 'Minimize');
    MiniPlayer player() => t.widget<MiniPlayer>(find.byType(MiniPlayer));
    final session = player().item.player;
    expect(player().compact, isFalse);
    await t.timedDragFrom(
      const Offset(164, 478),
      const Offset(0, -172),
      const Duration(milliseconds: 350),
    );
    await t.pumpAndSettle();
    expect(player().compact, isTrue);
    final chapter = find.text('Chapters');
    final where = t.getTopLeft(chapter);
    await click(t, 'Navigation');
    expect(player().compact, isFalse);
    expect(t.getTopLeft(chapter), where);
    expect(player().item.player, same(session));
    await click(t, 'Home');
    expect(player().compact, isFalse);
    expect(player().item.player, same(session));
    await t.pumpWidget(const SizedBox.shrink());
  });

  testWidgets('Author and series keep the book dock caption style', (t) async {
    await openPhone(t);
    await click(t, 'Details');
    await click(t, 'Listen');
    await click(t, 'Minimize');
    final mini = find.byType(MiniPlayer);
    final session = t.widget<MiniPlayer>(mini).item.player;
    TextStyle? caption(String label) => t
        .widget<RichText>(
          find.descendant(
            of: mini,
            matching: find.byWidgetPredicate(
              (w) =>
                  w is RichText &&
                  w.text.toPlainText() == label &&
                  w.text.style?.fontSize ==
                      (label == 'Chapter 1' ? 17.0 : 18.0),
            ),
          ),
        )
        .text
        .style;
    final title = caption('The River Gate');
    final chapter = caption('Chapter 1');
    await click(t, 'Details');
    for (final collection in ['Mae Linden', '2 of 2 in The Harbour novels']) {
      await click(t, collection);
      expect(t.widget<MiniPlayer>(mini).item.player, same(session));
      expect(caption('The River Gate'), title);
      expect(caption('Chapter 1'), chapter);
      await click(t, 'Back');
    }
    await t.pumpWidget(const SizedBox.shrink());
  });

  Rect lens(WidgetTester t) =>
      t.getRect(find.byKey(const ValueKey('tab-lens')));

  testWidgets('Home and Notebook share the moving tab selection', (t) async {
    await openPhone(t);

    final x = lens(t).left;
    final width = lens(t).width;
    await t.tap(button('Notebook').hitTestable());
    await t.pump();
    await t.pump(const Duration(milliseconds: 90));
    final crossing = lens(t).left;
    expect(lens(t).width, greaterThan(width));
    await t.pumpAndSettle();
    expect(crossing, inExclusiveRange(x, lens(t).left));
    expect(lens(t).width, closeTo(width, .01));
    expect(find.text('Home'), findsOneWidget);
    await t.tap(button('Home').hitTestable());
    await t.pump();
    await t.pump(const Duration(milliseconds: 86));
    final interrupted = lens(t);
    await t.tap(button('Library').hitTestable());
    await t.pump();
    expect(lens(t).center.dx, closeTo(interrupted.center.dx, .01));
    expect(lens(t).width, closeTo(interrupted.width, .01));
    await t.pumpAndSettle();
    expect(lens(t).center, t.getCenter(button('Library').hitTestable()));
    expect(button('Library').hitTestable(), findsOneWidget);
    await t.pumpWidget(const SizedBox.shrink());
  });

  for (final rtl in [false, true]) {
    for (final reduced in [false, true]) {
      testWidgets(
        'Portrait tabs track a held slide and cancel (rtl $rtl, reduced $reduced)',
        (t) async {
          phone(t);
          final visits = <String>[];
          await t.pumpWidget(
            _surface(_tabs(visits.add), rtl: rtl, reduced: reduced),
          );
          final start = t.getCenter(button('Home'));
          final ask = t.getCenter(button('Ask'));

          final edge = find.byType(PhoneTabEdge);
          expect(edge, findsNothing);
          final rest = lens(t).width;
          expect(rest, closeTo(76.8, .01));
          expect(start.dx, closeTo(rtl ? 402 - 63.4 : 63.4, .01));
          final finger = await t.startGesture(start);
          await t.pump();
          await t.pump(const Duration(milliseconds: 160));
          expect(lens(t).height, reduced ? 54 : greaterThan(62));
          expect(edge, reduced ? findsNothing : findsOneWidget);
          expect(visits, isEmpty);
          expect(button('Home').hitTestable(), findsOneWidget);
          await finger.moveTo(ask);
          await finger.moveBy(Offset(rtl ? -18 : 18, 0));
          await t.pump();
          expect(visits, isEmpty);
          expect(
            lens(t).width,
            reduced ? closeTo(rest, .01) : greaterThan(rest),
          );
          expect(
            lens(t).center.dx,
            closeTo(
              ask.dx +
                  (reduced
                      ? 0
                      : rtl
                      ? -18
                      : 18),
              .01,
            ),
          );
          if (!reduced) {
            for (final distance in [33.4, 35.4, 33.4, -35.4]) {
              await finger.moveTo(ask + Offset(rtl ? -distance : distance, 0));
              await t.pump();
              expect(
                lens(t).center.dx,
                closeTo(ask.dx + (rtl ? -distance : distance), .01),
              );
              expect(visits, isEmpty);
            }
          }
          await finger.cancel();
          await t.pumpAndSettle();
          expect(edge, findsNothing);
          expect(lens(t).width, closeTo(rest, .01));
          expect(lens(t).center.dx, closeTo(start.dx, .01));
          expect(visits, isEmpty);
          await t.dragFrom(start, ask - start);
          await t.pumpAndSettle();
          expect(visits, ['Ask']);
        },
      );
    }
  }

  for (final rtl in [false, true]) {
    testWidgets(
      'The player clears both moving targets and reverses in place (rtl $rtl)',
      (t) async {
        phone(t);
        const player = ValueKey('moving-player');
        final actions = <String>[];
        Future<void> show(bool compact) => t.pumpWidget(
          _surface(
            PhoneBar(
              nav: _tabs(actions.add),
              dest: Destination.home,
              compact: compact,
              searching: false,
              restore: () => actions.add('restore'),
              back: () => actions.add('back'),
              search: () => actions.add('find'),
              player: (_) => const SizedBox(height: 48, key: player),
            ),
            rtl: rtl,
          ),
        );
        Rect area() => t.getRect(find.byKey(player));
        void check() {
          for (final name in ['Search', 'Navigation']) {
            expect(button(name), findsOneWidget);
            expect(button(name).hitTestable(), findsOneWidget);
            final r = t.getRect(button(name));
            expect(t.getSize(button(name)), const Size.square(48));
            expect(
              area().overlaps(r),
              isFalse,
              reason: '$name $r behind ${area()}',
            );
          }
        }

        await show(false);
        final open = area();
        await show(true);
        await t.pump();
        await t.pump(const Duration(milliseconds: 48));
        check();
        expect(area().width, lessThan(open.width));
        expect(area().top, open.top);
        await t.tap(button('Search'));
        expect(actions, ['restore', 'find']);
        await t.pump(const Duration(milliseconds: 56));
        final before = area();
        await show(false);
        expect(area(), before);
        await t.pump();
        await t.pump(const Duration(milliseconds: 58));
        check();
        expect(area().width, greaterThan(before.width));
        await t.pump(const Duration(milliseconds: 51));
        expect(area(), open);
        await show(true);
        await t.pump();
        for (int i = 0; i < 23; i++) {
          await t.pump(const Duration(milliseconds: 16));
          check();
        }
        await show(false);
        await t.pump();
        await t.pump(const Duration(milliseconds: 155));
        check();
        await t.tap(button('Search'));
        expect(actions, ['restore', 'find', 'restore', 'find']);
        await t.pumpAndSettle();
        expect(area(), open);
      },
    );
  }

  testWidgets(
    'The phone keeps one live navigation layer during a reversible collapse',
    (t) async {
      phone(t);
      final actions = <String>[];
      const player = ValueKey('test-player');
      Future<void> show(
        bool closed, {
        bool search = false,
        bool reduced = false,
      }) => t.pumpWidget(
        _surface(
          PhoneBar(
            nav: _tabs(actions.add),
            dest: Destination.home,
            compact: closed,
            searching: search,
            search: () => actions.add('Search'),
            back: () => actions.add('Back'),
            restore: () => actions.add('Restore'),
            player: (_) => const SizedBox(key: player, height: 48),
          ),
          reduced: reduced,
        ),
      );
      Rect area() => t.getRect(find.byKey(player));
      Color icon(String name) => t
          .widget<NavigationMark>(
            find.descendant(
              of: button(name),
              matching: find.byType(NavigationMark),
            ),
          )
          .color;
      await show(false);
      final open = area();
      expect(open, const Rect.fromLTWH(20, 722, 362, 48));
      expect(t.getBottomLeft(find.byType(GlassTabs)).dy, 840);
      await show(true);
      await t.pump(const Duration(milliseconds: 89));
      expect(area().width, inExclusiveRange(236, open.width));
      expect(button('Library').hitTestable(), findsNothing);
      expect(button('Search').hitTestable(), findsOneWidget);
      final held = area();
      await show(false);
      expect(area(), held);
      await t.pumpAndSettle();
      expect(area(), open);
      await show(true);
      await t.pumpAndSettle();
      expect(area(), const Rect.fromLTWH(83, 785, 236, 48));
      expect(area().left - t.getRect(button('Navigation')).right, 8);
      expect(t.getRect(button('Search')).left - area().right, 8);
      for (final label in ['Navigation', 'Search']) {
        expect(t.getSize(button(label)), const Size.square(48));
        expect(t.getCenter(button(label)).dy, area().center.dy);
      }
      expect(icon('Navigation'), phoneTint);
      expect(icon('Search'), Colors.white);
      await t.tap(button('Search'));
      expect(actions, ['Restore', 'Search']);
      await show(true, search: true);
      expect(icon('Back'), Colors.white);
      expect(icon('Search'), phoneTint);
      await t.tap(button('Back'));
      expect(actions.last, 'Back');
      await show(false, reduced: true);
      await t.pump();
      expect(area(), open);
      expect(button('Library').hitTestable(), findsOneWidget);
    },
  );
}

Widget _tabs(ValueChanged<String> visit) => GlassTabs(
  index: 0,
  phone: true,
  tv: false,
  labels: true,
  tabs: [
    for (final name in ['Home', 'Library', 'Ask', 'Notebook', 'Search'])
      (title: name, icon: Icons.book, focus: null, open: () => visit(name)),
  ],
);

Widget _surface(Widget dock, {bool rtl = false, bool reduced = false}) =>
    MaterialApp(
      home: Scaffold(
        body: MediaQuery(
          data: MediaQueryData(
            size: const Size(402, 874),
            disableAnimations: reduced,
          ),
          child: Directionality(
            textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
            child: ToneScope(
              Tones.phoneDark,
              child: Stack(
                children: [
                  Positioned(left: 20, width: 362, bottom: 34, child: dock),
                ],
              ),
            ),
          ),
        ),
      ),
    );
