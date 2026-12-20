import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/kit.dart';
import 'package:wordperch_playground/reader/destinations.dart';
import 'package:wordperch_playground/reader/phone_bar.dart';
import 'package:wordperch_playground/ui/navigation_mark.dart';

import 'review_test.dart' show button;

void main() {
  void phone(WidgetTester t) {
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = const Size(402, 874);
    addTearDown(t.view.reset);
  }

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
          AnimatedPositionedDirectional lens() => t.widget(
            find.descendant(
              of: find.byType(GlassTabs),
              matching: find.byType(AnimatedPositionedDirectional),
            ),
          );
          final rest = lens().width!;
          expect(rest, closeTo(76.8, .01));
          expect(start.dx, closeTo(rtl ? 402 - 63.4 : 63.4, .01));
          final finger = await t.startGesture(start);
          await finger.moveTo(ask);
          await finger.moveBy(Offset(rtl ? -18 : 18, 0));
          await t.pump();
          expect(visits, isEmpty);
          expect(lens().width, reduced ? rest : greaterThan(rest));
          expect(
            lens().start! + lens().width! / 2,
            closeTo(177 + (reduced ? 0 : 10.8), .01),
          );
          await finger.cancel();
          await t.pumpAndSettle();
          expect(lens().width, rest);
          expect(lens().start!, closeTo(1, .01));
          expect(visits, isEmpty);
          await t.dragFrom(start, ask - start);
          await t.pumpAndSettle();
          expect(visits, ['Ask']);
        },
      );
    }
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
