import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/corners/host.dart';
import 'package:wordperch_playground/reader/listening/heard_page.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_session.dart';

import 'support/phone_tour.dart';
import 'support/reads_aloud.dart';
import 'support/recording.dart';
import 'support/targets.dart';

const _corners = ['Close book', 'Add bookmark', 'More', 'Reading mode'];
const _names = {
  ReadingWay.page: 'Page',
  ReadingWay.listen: 'Listen',
  ReadingWay.focus: 'Focus',
};
const _bare = FakeViewPadding(top: 24, bottom: 16);

const _windows = <(String, Size, FakeViewPadding?)>[
  ('a phone', Size(402, 874), null),
  ('a phone on its side', Size(874, 402), null),
  ('a small phone', Size(320, 568), _bare),
  ('a small phone on its side', Size(568, 320), _bare),
  ('an Android phone on its side', Size(800, 360), _bare),
  ('half an upright phone', Size(412, 420), _bare),
  ('half a phone on its side', Size(400, 360), _bare),
  ('a tablet', Size(834, 1194), _bare),
  ('a tablet on its side', Size(1194, 834), _bare),
  ('half a tablet', Size(507, 834), _bare),
  ('a third of a tablet', Size(320, 1024), _bare),
  ('a browser', Size(1440, 900), FakeViewPadding.zero),
  ('a low browser window', Size(1000, 480), FakeViewPadding.zero),
];

class _Player {
  _Player(this.tour);
  final PhoneTour tour;
  WidgetTester get tester => tour.tester;
  int actions = 0;

  ReadingSession get r =>
      tester.widget<CornersHost>(find.byType(CornersHost)).r;
  List<Target> get targets {
    final screen = Offset.zero & tester.view.physicalSize;
    return [
      for (final target in targetsOn(tester))
        if (target.place.width < screen.width * .8 ||
            target.place.height < screen.height * .5)
          target,
    ];
  }

  Rect? place(String name) => [
    for (final target in targets)
      if (target.name == name) target.place,
  ].firstOrNull;

  Future<void> tap(String name) async {
    final at = place(name);
    expect(at, isNotNull, reason: '$name among ${targets.map((t) => t.name)}');
    actions++;
    await tester.tapAt(at!.center);
    await tour.settle(40);
  }

  Future<void> choose(ReadingWay way) async {
    await tap('Reading mode');
    await tap(_names[way]!);
    await tour.settle(40);
  }

  Future<void> back() async {
    actions++;
    await tester.binding.handlePopRoute();
    await tour.settle(40);
  }

  int spent() {
    final made = actions;
    actions = 0;
    return made;
  }

  void clear(String where) {
    final screen = Offset.zero & tester.view.physicalSize;
    final all = targets;
    for (final (i, one) in all.indexed) {
      final seen = one.place.intersect(screen);
      final essential =
          _corners.contains(one.name) ||
          const {'Play', 'Pause', 'Chapters'}.contains(one.name) ||
          one.name.contains(' sentence') ||
          one.name.startsWith('Playback speed');
      if (essential) {
        expect(
          seen.width >= 44 && seen.height >= 44,
          isTrue,
          reason: '${one.name} is only ${seen.size} in $where',
        );
      }
      for (final other in all.skip(i + 1)) {
        if (other.name == one.name) continue;
        final both = one.place.intersect(other.place);
        expect(
          both.width > .5 && both.height > .5,
          isFalse,
          reason:
              '${one.name} at ${one.place} lies on '
              '${other.name} at ${other.place} in $where',
        );
      }
    }
  }
}

Future<void> _open(
  WidgetTester tester,
  Future<void> Function(_Player player) body, {
  Size screen = const Size(402, 874),
  FakeViewPadding? edges,
  double text = 1,
}) => PhoneTour.run(tester, screen: screen, edges: edges, textScale: text, (
  tour,
) async {
  tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
  final book = await tour.session.catalog.book('test');
  await tour.show(ReadingPage(tour.session, book, null));
  await tour.settle(40);
  await body(_Player(tour));
});

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final text in const [1.0, 1.4, 2.0, 3.1]) {
    for (final (window, screen, edges) in _windows) {
      testWidgets(
        'every control is whole and clear in $window, text at $text',
        (tester) async {
          await _open(tester, screen: screen, edges: edges, text: text, (
            player,
          ) async {
            final r = player.r;
            await r.load(2, 300);
            await player.tour.settle(20);
            Map<String, Rect?>? corners;
            for (final way in const [
              ReadingWay.focus,
              ReadingWay.listen,
              ReadingWay.page,
            ]) {
              await player.choose(way);
              player.clear('${way.name} in $window');
              final now = {
                for (final name in _corners) name: player.place(name),
              };
              expect(now.values, everyElement(isNotNull));
              corners ??= now;
              expect(now, corners, reason: '${way.name} in $window');
              expect((r.section, r.offset), (2, 300), reason: way.name);
              expect(r.playing || r.speaking.value, isFalse, reason: way.name);
            }
          });
        },
      );

      testWidgets('a recording is whole and clear in $window, text at $text', (
        tester,
      ) async {
        await PhoneTour.run(
          tester,
          screen: screen,
          edges: edges,
          textScale: text,
          (tour) async {
            final book = Recording(
              names: const ['The Ticket Office', 'Fog on the Quay', 'Low Tide'],
              chapterHere: 2,
              leftInBook: const Duration(hours: 6, minutes: 24),
            );
            await tour.show(HeardPage(tour.session, book, close: () {}));
            await tour.settle(20);
            _Player(tour).clear(window);
            expect(_Player(tour).place('Play'), isNotNull);
          },
        );
      });
    }
  }

  testWidgets('nothing plays until Play, and every step keeps its count', (
    tester,
  ) async {
    final voice = Voice(tester);
    await _open(tester, (player) async {
      final r = player.r;
      void quiet(String after) {
        expect(r.playing, isFalse, reason: after);
        expect(r.speaking.value, isFalse, reason: after);
        expect(voice.said, isEmpty, reason: after);
      }

      quiet('opening the book');
      await r.load(2, 300);
      for (final way in const [
        ReadingWay.focus,
        ReadingWay.listen,
        ReadingWay.page,
        ReadingWay.listen,
        ReadingWay.focus,
      ]) {
        player.spent();
        await player.choose(way);
        expect(player.spent(), 2, reason: 'to ${way.name}');
        quiet('choosing ${way.name}');
        for (final row in const [
          'Themes & Settings',
          'Contents',
          'Find in book',
        ]) {
          await player.tap('More');
          await player.tap(row);
          quiet('opening $row in ${way.name}');
          await player.back();
          expect(player.spent(), 3);
          quiet('closing $row in ${way.name}');
          expect((r.section, r.offset), (2, 300), reason: row);
          expect(find.byType(ReadingPage), findsOneWidget);
        }
        for (final state in const [
          AppLifecycleState.inactive,
          AppLifecycleState.hidden,
          AppLifecycleState.paused,
          AppLifecycleState.hidden,
          AppLifecycleState.inactive,
          AppLifecycleState.resumed,
        ]) {
          tester.binding.handleAppLifecycleStateChanged(state);
        }
        await player.tour.settle(10);
        quiet('coming back to the app in ${way.name}');
      }

      await tester.tapAt(const Offset(201, 437));
      await player.tour.settle(4);
      expect(r.playing, isTrue);
      await tester.tapAt(const Offset(201, 437));
      await player.tour.settle(20);
      quiet('one tap to pause Focus');

      await player.choose(ReadingWay.listen);
      player.spent();
      await player.tap('Play');
      expect(player.spent(), 1);
      expect(voice.said, isNotEmpty);
      voice.said.clear();
      await player.tap('Pause');
      expect(player.spent(), 1);
    });
  });

  for (final way in ReadingWay.values) {
    testWidgets('one step leaves from ${way.name}', (tester) async {
      await _open(tester, (player) async {
        if (way != ReadingWay.page) await player.choose(way);
        player.spent();
        await player.back();
        expect(player.spent(), 1);
        expect(find.byType(ReadingPage), findsNothing);
      });
    });
  }

  testWidgets('Space starts and stops with a keyboard, and Escape leaves', (
    tester,
  ) async {
    await _open(tester, screen: const Size(1440, 900), (player) async {
      await player.choose(ReadingWay.focus);
      final r = player.r;
      expect(r.playing, isFalse);
      await tester.sendKeyEvent(LogicalKeyboardKey.space);
      await player.tour.settle(3);
      expect(r.playing, isTrue);
      await tester.sendKeyEvent(LogicalKeyboardKey.space);
      await player.tour.settle(10);
      expect(r.playing, isFalse);
      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await player.tour.settle(40);
      expect(find.byType(ReadingPage), findsNothing);
    });
  });
}
