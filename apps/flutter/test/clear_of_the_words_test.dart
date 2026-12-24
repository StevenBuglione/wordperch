import 'dart:io';
import 'dart:math' as math;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/focus/frame.dart';
import 'package:wordperch_playground/reader/focus/surroundings.dart';
import 'package:wordperch_playground/reader/focus/word.dart';
import 'package:wordperch_playground/reader/live/orb.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/page_timeline.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/ui/press.dart';

import 'support/evening.dart';
import 'support/phone_tour.dart';

const upright = [
  Size(320, 568),
  Size(375, 667),
  Size(375, 812),
  Size(402, 874),
  Size(430, 932),
];
const largest = 3.12;

FakeViewPadding edges(Size screen) {
  final upright = screen.height > screen.width;
  if (math.max(screen.width, screen.height) < 700) {
    return upright ? const FakeViewPadding(top: 20) : FakeViewPadding.zero;
  }
  final island = screen.shortestSide > 380 ? 62.0 : 50.0;
  return upright
      ? FakeViewPadding(top: island, bottom: 34)
      : FakeViewPadding(left: island, right: island, bottom: 21);
}

String called(Size screen, double scale) =>
    '${screen.width.toInt()}x${screen.height.toInt()} at $scale';

Rect bounds(Element element) {
  final box = element.renderObject! as RenderBox;
  return MatrixUtils.transformRect(
    box.getTransformTo(null),
    Offset.zero & box.size,
  );
}

List<(String, Rect)> texts(Finder inside, {Finder? outside}) {
  final not = {...?outside?.evaluate()};
  final found = <(String, Rect)>[];
  void look(Element element) {
    if (not.contains(element)) return;
    final object = element.renderObject;
    if (element is RenderObjectElement &&
        object is RenderParagraph &&
        object.attached &&
        object.hasSize &&
        !object.size.isEmpty) {
      final words = object.text.toPlainText();
      if (words.trim().isNotEmpty) found.add((words, bounds(element)));
    }
    element.visitChildren(look);
  }

  inside.evaluate().forEach(look);
  return found;
}

void clear(Size screen, String state) {
  final orb = bounds(find.byType(LiveOrb).evaluate().single);
  final page = find.byType(ReadingPage);
  Finder on(Type kind) =>
      find.descendant(of: page, matching: find.byType(kind));
  final whole = Offset.zero & screen;
  final island = edges(screen);
  expect(
    orb.left >= island.left && orb.right <= screen.width - island.right,
    isTrue,
    reason: '$state: the orb $orb is under the edge of the screen',
  );
  final others = [
    ...texts(page, outside: find.byType(PageBody)),
    for (final bar in on(PageTimeline).evaluate())
      ('the progress', bounds(bar)),
    for (final press in on(Press).evaluate())
      if (bounds(press).height < whole.height / 3)
        ((press.widget as Press).name, bounds(press)),
  ];
  for (final (label, taken) in others) {
    expect(
      orb.overlaps(taken),
      isFalse,
      reason: '$state: the orb $orb meets "$label" $taken',
    );
  }
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> photograph(PhoneTour tour, String name) async {
    final folder = Platform.environment['CLEAR_PICTURES'];
    if (folder == null) return;
    await tour.photograph('$folder/${name.replaceAll(' ', '-')}.png');
  }

  Future<void> focus(PhoneTour tour) async {
    await tour.tap('Reading mode');
    await tour.tap('Focus');
    await tour.settle(20);
  }

  for (final screen in upright) {
    for (final scale in [1.0, 2.0, largest]) {
      final at = called(screen, scale);
      testWidgets('the coming words stay clear of the title, $at', (
        tester,
      ) async {
        await evening(
          tester,
          screen: screen,
          textScale: scale,
          edges: edges(screen),
          (evening) async {
            await focus(evening.tour);
            for (final picking in [false, true]) {
              if (picking) await evening.tour.tapStarting('Reading mode');
              final state = '$at ${picking ? 'picking' : 'resting'}';
              await photograph(evening.tour, 'words $state');
              final coming = find.byType(WordSurroundings);
              if (scale == 1) {
                expect(texts(coming), isNotEmpty, reason: state);
              }
              final near = [
                ...texts(coming),
                for (final word in find.byType(FocusWord).evaluate())
                  ('the word', bounds(word)),
              ];
              final others = texts(
                find.byType(FocusFrame),
                outside: find.byWidgetPredicate(
                  (widget) => widget is WordSurroundings || widget is FocusWord,
                ),
              );
              for (final (words, room) in near) {
                for (final (label, taken) in others) {
                  expect(
                    room.overlaps(taken),
                    isFalse,
                    reason: '$state: "$words" $room meets "$label" $taken',
                  );
                }
              }
            }
          },
        );
      });
    }
  }

  for (final portrait in upright) {
    for (final screen in [portrait, portrait.flipped]) {
      for (final scale in [1.0, largest]) {
        for (final mode in ['Page', 'Listen', 'Focus']) {
          final at = '$mode ${called(screen, scale)}';
          testWidgets('the resting call covers nothing in $at', (tester) async {
            await evening(
              tester,
              screen: screen,
              textScale: scale,
              edges: edges(screen),
              (evening) async {
                await evening.showBars();
                if (mode != 'Page') {
                  await evening.tour.tapStarting('Reading mode');
                  await evening.tour.tap(mode);
                  await evening.tour.settle(20);
                }
                await evening.talk();
                await evening.minimise();
                await evening.showBars();
                for (final picking in [false, true]) {
                  if (picking) {
                    if (mode == 'Listen') continue;
                    await evening.tour.tapStarting('Reading mode');
                  }
                  final state = '$at ${picking ? 'picking' : 'resting'}';
                  await photograph(evening.tour, 'call $state');
                  clear(screen, state);
                }
              },
            );
          });
        }
      }
    }
  }

  for (final screen in const [Size(375, 667), Size(402, 874), Size(874, 402)]) {
    for (final mode in ['Page', 'Listen', 'Focus']) {
      final at = '$mode ${called(screen, 1)}';
      testWidgets('the call can rest in every corner of $at', (tester) async {
        await evening(tester, screen: screen, edges: edges(screen), (
          evening,
        ) async {
          await evening.showBars();
          if (mode != 'Page') {
            await evening.tour.tapStarting('Reading mode');
            await evening.tour.tap(mode);
            await evening.tour.settle(20);
          }
          await evening.talk();
          await evening.minimise();
          await evening.showBars();
          for (final corner in [
            Alignment.topLeft,
            Alignment.topRight,
            Alignment.bottomLeft,
            Alignment.bottomRight,
          ]) {
            final from = tester.getCenter(find.byType(LiveOrb));
            final to = (corner * .8).alongSize(screen);
            await tester.dragFrom(from, to - from);
            await evening.tour.settle(20);
            final now = tester.getCenter(find.byType(LiveOrb));
            expect(now.dx > screen.width / 2, corner.x > 0, reason: at);
            await photograph(evening.tour, 'corner $corner $at');
            clear(screen, '$at $corner');
          }
        });
      });
    }
  }
}
