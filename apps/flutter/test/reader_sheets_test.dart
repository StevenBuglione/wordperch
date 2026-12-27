import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/ui/form_card.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';
import 'package:wordperch_playground/ui/wp_glyph.dart';

import 'support/couch.dart';
import 'support/phone_tour.dart';
import 'support/player_tour.dart';
import 'support/reads_aloud.dart';
import 'support/tv_sofa.dart';

const _sheets = ['X-Ray', 'Contents', 'Find in book', 'Themes & Settings'];
const _person = 'Mara';
const _bare = FakeViewPadding(top: 24, bottom: 16);
const _windows = <(String, Size, FakeViewPadding?, double)>[
  ('a phone', Size(402, 874), null, 1),
  ('a phone with large text', Size(402, 874), null, 2),
  ('a phone on its side', Size(874, 402), null, 1),
  ('a phone on its side with large text', Size(874, 402), null, 2),
  ('half an upright phone', Size(412, 420), _bare, 1),
  ('a tablet', Size(834, 1194), _bare, 1),
];

extension on PlayerTour {
  int get layers => find.byType(ModalBarrier).evaluate().length;

  Rect? get list {
    Rect? tallest;
    for (final found in find.byType(Scrollable).hitTestable().evaluate()) {
      final state = (found as StatefulElement).state as ScrollableState;
      if (state.axisDirection != AxisDirection.down ||
          ModalRoute.of(found)?.isCurrent != true) {
        continue;
      }
      final box = found.renderObject! as RenderBox;
      final place = box.localToGlobal(Offset.zero) & box.size;
      if (tallest == null || place.height > tallest.height) tallest = place;
    }
    return tallest;
  }

  Future<void> pull(Offset from, Offset by, {double speed = 900}) async {
    await tester.flingFrom(from, by, speed);
    await tour.settle(40);
  }

  bool sheetAt(Offset point) {
    final hit = HitTestResult();
    tester.binding.hitTestInView(hit, point, tester.view.viewId);
    final barriers = {
      for (final barrier in find.byType(ModalBarrier).evaluate())
        barrier.renderObject,
    };
    final first = hit.path.map((entry) => entry.target).toList();
    return first.isNotEmpty && !barriers.contains(first.first);
  }
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (window, screen, edges, text) in _windows) {
    for (final way in ReadingWay.values) {
      testWidgets('each sheet over ${way.name} closes the same ways '
          'in $window', (tester) async {
        final voice = Voice(tester);
        await openPlayer(tester, screen: screen, edges: edges, text: text, (
          player,
        ) async {
          final r = player.r;
          await r.load(2, 300);
          if (way != ReadingWay.page) await player.choose(way);
          final ground = player.layers;

          Future<void> open(String sheet) async {
            await player.tap('More');
            await player.tap(sheet);
            expect(tester.takeException(), isNull, reason: sheet);
            expect(player.layers, ground + 1, reason: '$sheet opens');
          }

          void closed(String how) {
            expect(player.layers, ground, reason: how);
            expect(find.byType(ReadingPage), findsOneWidget, reason: how);
            expect((r.section, r.offset), (2, 300), reason: how);
            expect(r.playing || r.speaking.value, isFalse, reason: how);
            expect(voice.said, isEmpty, reason: how);
            expect(player.place('Reading mode'), isNotNull, reason: how);
          }

          for (final sheet in _sheets) {
            await open(sheet);
            await player.back();
            closed('Back from $sheet');

            await open(sheet);
            final list = player.list!;
            final inside = Offset(
              list.left + list.width * .5,
              list.top + list.height * .3,
            );
            expect(
              player.sheetAt(Offset(inside.dx, screen.height - 9)),
              isTrue,
              reason: '$sheet reaches the bottom',
            );
            await player.pull(inside, const Offset(0, -120));
            expect(player.layers, ground + 1, reason: 'scrolling $sheet');
            await player.pull(inside, const Offset(0, 400), speed: 500);
            if (player.layers > ground) {
              await player.pull(inside, const Offset(0, 300));
            }
            closed('a pull on the list of $sheet');
          }
        });
      });
    }
  }

  for (final (window, screen) in const [
    ('a phone', Size(402, 874)),
    ('a phone on its side', Size(874, 402)),
    ('a tablet', Size(834, 1194)),
  ]) {
    for (final (sheet, deeper) in const [
      ('Themes & Settings', 'Customize'),
      ('X-Ray', _person),
    ]) {
      testWidgets('Back leaves one level of $sheet and a pull leaves it whole '
          'on $window', (tester) async {
        await openPlayer(tester, screen: screen, (player) async {
          final ground = player.layers;
          final inner = find.descendant(
            of: find.byWidgetPredicate(
              (one) => one is BottomSheet || one is FormCard,
            ),
            matching: find.textContaining(deeper),
          );
          Future<void> goIn() async {
            await player.tap('More');
            await player.tap(sheet);
            await tester.ensureVisible(inner.first);
            await player.tour.settle();
            await tester.tap(inner.first);
            await player.tour.settle(40);
            expect(player.layers, ground + 1, reason: 'inside $sheet');
          }

          await goIn();
          final within = _said(tester);
          await player.back();
          expect(player.layers, ground + 1, reason: 'one level back');
          expect(_said(tester), isNot(within));
          await player.back();
          expect(player.layers, ground, reason: 'the sheet closes');

          await goIn();
          final list = player.list!;
          final inside = Offset(
            list.left + list.width * .5,
            list.top + list.height * .3,
          );
          await player.pull(inside, const Offset(0, 300), speed: 1200);
          expect(player.layers, ground, reason: 'pulled away');
          expect(find.byType(ReadingPage), findsOneWidget);
        });
      });
    }
  }

  testWidgets('the four sheets of a book float in the same glass', (
    tester,
  ) async {
    for (final screen in const [Size(402, 874), Size(1194, 834)]) {
      await openPlayer(tester, screen: screen, (player) async {
        final shapes = <String, (double, double, double)>{};
        for (final sheet in _sheets) {
          await player.tap('More');
          await player.tap(sheet);
          final glass = find.descendant(
            of: find.byWidgetPredicate(
              (one) => one is BottomSheet || one is FormCard,
            ),
            matching: find.byType(GlassSurface),
          );
          final card = tester.getRect(glass.first);
          shapes[sheet] = (card.left, card.right, card.bottom);
          await player.back();
        }
        expect(shapes['X-Ray'], shapes['Contents']);
        expect(shapes['X-Ray'], shapes['Find in book']);
        if (screen.width < 600) {
          expect(shapes['X-Ray'], shapes['Themes & Settings']);
        }
      });
    }
  });

  testWidgets('the marks in a row of X-Ray are one size', (tester) async {
    await openPlayer(tester, (player) async {
      await player.tap('More');
      await player.tap('X-Ray');
      await tester.tap(find.text(_person).hitTestable().last);
      await player.tour.settle(40);
      Size mark(IconData icon) => tester.getSize(
        find.byWidgetPredicate((one) => one is WpGlyph && one.icon == icon),
      );
      expect(mark(Icons.bookmark_outline), mark(Icons.search));
      expect(mark(Icons.bookmark_outline), mark(Icons.forum_outlined));
    });
  });

  testWidgets('Escape closes one layer and gives the button back its place', (
    tester,
  ) async {
    await openPlayer(tester, screen: const Size(1440, 900), (player) async {
      final r = player.r;
      await r.load(2, 300);
      final ground = player.layers;
      for (final sheet in const ['Contents', 'Themes & Settings']) {
        for (var i = 0; i < 12; i++) {
          if (_focused().contains('More')) break;
          await tester.sendKeyEvent(LogicalKeyboardKey.tab);
          await player.tour.settle(2);
        }
        expect(_focused(), contains('More'));
        await tester.sendKeyEvent(LogicalKeyboardKey.enter);
        await player.tour.settle(20);
        await player.tap(sheet);
        expect(player.layers, greaterThan(ground), reason: sheet);
        await tester.sendKeyEvent(LogicalKeyboardKey.escape);
        await player.tour.settle(20);
        expect(player.layers, ground, reason: sheet);
        expect(find.byType(ReadingPage), findsOneWidget);
        expect(_focused(), contains('More'), reason: 'after $sheet');
        expect((r.section, r.offset), (2, 300));
        expect(r.playing, isFalse);
      }
    });
  });

  for (final (name, screen, edges, scale) in _windows) {
    if (scale != 1) continue;
    for (final way in ReadingWay.values) {
      testWidgets('Right goes on and Escape leaves ${way.name} on $name with '
          'a corner button in use', (tester) async {
        await openPlayer(tester, screen: screen, edges: edges, (player) async {
          if (way != ReadingWay.page) await player.choose(way);
          for (var i = 0; i < 24; i++) {
            if (_focused().contains('More')) break;
            await tester.sendKeyEvent(LogicalKeyboardKey.tab);
            await player.tour.settle(2);
          }
          expect(_focused(), contains('More'));
          final r = player.r, at = r.offset;
          await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
          await player.tour.settle(10);
          expect(r.offset, greaterThan(at));
          expect(r.playing, isFalse);
          expect(_focused(), contains('More'));
          await tester.sendKeyEvent(LogicalKeyboardKey.escape);
          await player.tour.settle(40);
          expect(find.byType(ReadingPage), findsNothing);
        });
      });
    }
  }

  for (final way in ReadingWay.values) {
    testWidgets('a remote closes each panel over ${way.name} in one step and '
        '${way == ReadingWay.page ? 'is back on its button' : 'Play waits'}', (
      tester,
    ) async {
      final voice = Voice(tester);
      await TvSofa.run(tester, (sofa) async {
        await sofa.open();
        final tv = sofa.controls, couch = Couch(tester);
        tv.setMode(way);
        await sofa.tour.settle();
        final at = (tv.r.section, tv.r.offset);
        bool covered() {
          final page = find.byType(ReadingPage, skipOffstage: false);
          return ModalRoute.of(tester.element(page))?.isCurrent != true;
        }

        await sofa.press(LogicalKeyboardKey.contextMenu);
        expect(couch.lit, hasLength(1));
        for (final panel in const [
          'Contents',
          'Ask',
          'X-Ray',
          'Themes & Settings',
          'More',
        ]) {
          for (var i = 0; i < 9 && couch.lit.single != panel; i++) {
            await sofa.press(LogicalKeyboardKey.arrowRight);
          }
          expect(couch.lit, [panel], reason: way.name);
          await sofa.press(LogicalKeyboardKey.select);
          await sofa.tour.settle(20);
          expect(covered(), isTrue, reason: '$panel opens');
          await couch.back();
          await sofa.tour.settle(20);
          expect(covered(), isFalse, reason: '$panel closes');
          expect(find.byType(ReadingPage), findsOneWidget);
          expect((tv.r.section, tv.r.offset), at, reason: panel);
          expect(tv.playing || voice.said.isNotEmpty, isFalse, reason: panel);
          if (way == ReadingWay.page) {
            expect(couch.lit, [panel], reason: 'back from $panel');
          } else {
            expect(couch.lit, isEmpty, reason: 'back from $panel');
            await sofa.press(LogicalKeyboardKey.contextMenu);
          }
        }
        if (way == ReadingWay.page) return;
        await sofa.press(LogicalKeyboardKey.escape);
        await tester.sendKeyEvent(LogicalKeyboardKey.select);
        await tester.pump();
        expect(tv.playing, isTrue);
        tv.pause();
        await sofa.tour.settle();
      });
    });
  }
}

List<String> _said(WidgetTester tester) => [
  for (final one in find.byType(Text).hitTestable().evaluate())
    ?(one.widget as Text).data,
];

String _focused() {
  final at = FocusManager.instance.primaryFocus?.context;
  if (at == null) return '';
  final names = <String>[];
  void look(Element element) {
    if (element.widget case Semantics(:final properties)) {
      if (properties.label case final label?) names.add(label);
    }
    if (element.widget case Tooltip(:final message?)) names.add(message);
    if (element.widget case Text(:final data?)) names.add(data);
    element.visitChildren(look);
  }

  look(at as Element);
  at.visitAncestorElements((element) {
    if (element.widget case Semantics(:final properties)) {
      if (properties.label case final label?) names.add(label);
    }
    if (element.widget case Tooltip(:final message?)) names.add(message);
    return names.length < 3 && element.widget is! Scaffold;
  });
  return names.join('|');
}
