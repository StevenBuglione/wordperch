import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/front/couch/listen_button.dart';
import 'package:wordperch_playground/reader/listen_tv.dart';
import 'package:wordperch_playground/reader/tv/panel.dart';
import 'package:wordperch_playground/reader/tv/playing.dart';
import 'package:wordperch_playground/ui/couch/button.dart';
import 'package:wordperch_playground/ui/couch/free_spot.dart';
import 'package:wordperch_playground/ui/couch/glass.dart';

import 'support/phone_tour.dart';
import 'support/reads_aloud.dart';
import 'support/tv_sofa.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  final sign = find.byType(TvPlaying);

  Future<void> away(
    WidgetTester tester,
    Future<void> Function(TvSofa sofa) body,
  ) async {
    final voice = Voice(tester);
    await TvSofa.run(tester, (sofa) async {
      await sofa.open();
      sofa.controls.startListening();
      await sofa.tour.settle(10);
      await voice.word(0, 3);
      await sofa.tour.settle(10);
      expect(sign, findsNothing);
      await sofa.press(LogicalKeyboardKey.escape);
      await sofa.tour.settle(20);
      await body(sofa);
    });
  }

  Finder said(String state) =>
      find.bySemanticsLabel(RegExp('^$state, '), skipOffstage: false);

  testWidgets('a voice that reads on is seen, and the play key holds it', (
    tester,
  ) async {
    await away(tester, (sofa) async {
      expect(sign, findsOneWidget);
      expect(said('Reading aloud'), findsOneWidget);
      expect(tester.getTopRight(sign).dx, greaterThan(1800));
      await sofa.press(LogicalKeyboardKey.mediaPlayPause);
      await sofa.tour.settle(6);
      expect(said('Paused'), findsOneWidget);
      await sofa.press(LogicalKeyboardKey.mediaPlayPause);
      await sofa.tour.settle(6);
      expect(said('Reading aloud'), findsOneWidget);
    });
  });

  testWidgets('the first button on Home holds the voice, then opens the book', (
    tester,
  ) async {
    await away(tester, (sofa) async {
      CouchButton button() => tester.widget<CouchButton>(
        find
            .descendant(
              of: find.byType(ListenButton),
              matching: find.byType(CouchButton),
            )
            .first,
      );
      expect(button().name, 'Pause');
      expect(button().value, isNull);
      button().run();
      await sofa.tour.settle(20);
      expect(sofa.controls.playing, isFalse);
      expect(button().name, 'Listen');
      expect(said('Paused'), findsOneWidget);
      button().run();
      await sofa.tour.settle(20);
      expect(sign, findsNothing);
      expect(find.byType(TvListen), findsOneWidget);
    });
  });

  testWidgets('a panel is never under the sign', (tester) async {
    await away(tester, (sofa) async {
      final fade = find.descendant(
        of: sign,
        matching: find.byType(AnimatedOpacity),
      );
      double shown() => tester.widget<AnimatedOpacity>(fade.first).opacity;
      expect(shown(), 1);
      sofa.tour.start(
        showTvPanel<void>(
          sofa.tour.context,
          (_) => TvPanel('Panel', TvLine('One', run: () {}, first: true)),
        ),
      );
      await sofa.tour.settle(10);
      expect(shown(), 0);
      await tester.binding.handlePopRoute();
      await sofa.tour.settle(10);
      expect(shown(), 1);
    });
  });

  testWidgets('a hint finds no room where the sign stands', (tester) async {
    await away(tester, (sofa) async {
      final glass = tester.getRect(
        find.descendant(of: sign, matching: find.byType(CouchGlass)),
      );
      const hint = Size(200, 56);
      final spot = FreeSpot.find(
        tester.element(find.byType(ListenButton).first),
        hint,
        lit: const Rect.fromLTRB(0, 130, 1920, 1080),
        safe: const EdgeInsets.symmetric(horizontal: 80, vertical: 24),
      );
      expect(spot, isNotNull);
      expect((spot! & hint).overlaps(glass), isFalse, reason: '$spot, $glass');
    });
  });

  testWidgets('opening the book again takes the sign away', (tester) async {
    await away(tester, (sofa) async {
      await sofa.open();
      await sofa.tour.settle(20);
      expect(sign, findsNothing);
    });
  });
}
