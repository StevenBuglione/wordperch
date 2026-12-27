import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/phone_tour.dart';
import 'support/player_tour.dart';
import 'support/reads_aloud.dart';

const _sheets = ['X-Ray', 'Contents', 'Find in book', 'Themes & Settings'];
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
}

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
