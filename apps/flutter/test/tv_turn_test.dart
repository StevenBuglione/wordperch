import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/data/test_rounds.dart';
import 'package:wordperch_playground/domain/focus_turn.dart';
import 'package:wordperch_playground/reader/finished_book.dart';
import 'package:wordperch_playground/reader/focus/turn_stage.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/test_me/couch/page.dart';
import 'package:wordperch_playground/reader/tv/go.dart';
import 'package:wordperch_playground/reader/tv/turn.dart';

import 'support/phone_tour.dart';
import 'support/reads_aloud.dart';
import 'support/test_rounds.dart';
import 'support/tv_sofa.dart';

const ok = LogicalKeyboardKey.select;
const right = LogicalKeyboardKey.arrowRight;
const back = LogicalKeyboardKey.escape;
const play = LogicalKeyboardKey.mediaPlayPause;

Completer<void>? slow;
int waited = 0;

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> wait(TvSofa sofa, int seconds) async {
    for (var i = 0; i < seconds * 10; i++) {
      await sofa.tester.pump(const Duration(milliseconds: 100));
    }
  }

  Future<void> finish(TvSofa sofa, ReadingWay way, Voice voice) async {
    final tv = sofa.controls, r = tv.r;
    switch (way) {
      case ReadingWay.page:
        for (var i = 0; i < 60 && !r.turns.active; i++) {
          await sofa.press(right);
        }
      case ReadingWay.focus || ReadingWay.listen:
        tv.setMode(way);
        await sofa.tour.settle();
        r.seek(r.text.trimRight().lastIndexOf(' ') + 1);
        tv.play();
        for (var i = 0; i < 200 && !r.turns.active; i++) {
          await sofa.tester.pump(const Duration(milliseconds: 100));
          if (way == ReadingWay.listen) await voice.done();
        }
    }
    await sofa.tester.pump(const Duration(milliseconds: 500));
    expect(r.turns.active, isTrue);
    expect(find.byType(TvTurn), findsOneWidget);
  }

  List<String> choices(TvSofa sofa) => [
    for (final go in sofa.tester.widgetList<TvGo>(find.byType(TvGo))) go.name,
  ];
  String chosen(TvSofa sofa) => sofa.tester
      .widgetList<TvGo>(find.byType(TvGo))
      .singleWhere((go) => go.lit)
      .name;

  void turn(
    String name,
    ReadingWay way,
    Future<void> Function(TvSofa sofa) body, {
    TestRounds? rounds,
    double textScale = 1,
  }) => testWidgets('${way.name}: $name', (tester) {
    final voice = Voice(tester);
    return TvSofa.run(tester, (sofa) async {
      sofa.session.testRounds = rounds;
      await sofa.open();
      await finish(sofa, way, voice);
      await body(sofa);
    }, textScale: textScale);
  });

  for (final way in ReadingWay.values) {
    turn('the next chapter starts by itself', way, (sofa) async {
      final tv = sofa.controls, at = tv.r.section;
      expect(choices(sofa), ['Continue', 'Look back', 'Done']);
      expect(chosen(sofa), 'Continue');
      await wait(sofa, 10);
      expect(tv.r.section, at + 1);
      expect(tv.r.turns.active, isFalse);
      expect(tv.way, way);
      expect(tv.playing, way != ReadingWay.page);
      tv.pause();
    });

    turn('any other key makes it wait, Back stays', way, (sofa) async {
      final tv = sofa.controls, at = tv.r.section;
      await sofa.press(right);
      expect(chosen(sofa), 'Look back');
      await wait(sofa, 12);
      expect(tv.r.section, at);
      expect(tv.r.turns.active, isTrue);
      await sofa.press(back);
      expect(tv.r.turns.active, isFalse);
      expect(find.byType(ReadingPage), findsOneWidget);
      expect(tv.playing, isFalse);
    });
  }

  turn('Play goes on at once', ReadingWay.listen, (sofa) async {
    final tv = sofa.controls, at = tv.r.section;
    await sofa.press(play);
    await wait(sofa, 1);
    expect(tv.r.section, at + 1);
    expect(tv.playing, isTrue);
    tv.pause();
  });

  turn('Done leaves the book', ReadingWay.listen, (sofa) async {
    await sofa.press(right, 2);
    expect(chosen(sofa), 'Done');
    await sofa.press(ok);
    await sofa.tour.settle();
    expect(find.byType(ReadingPage), findsNothing);
  });

  turn(
    'Test me stands here when there are questions, and comes back',
    ReadingWay.listen,
    (sofa) async {
      expect(choices(sofa), ['Continue', 'Look back', 'Test me', 'Done']);
      await sofa.press(right, 2);
      await sofa.press(ok);
      await sofa.tour.settle();
      expect(find.byType(CouchTestPage), findsOneWidget);
      await sofa.tester.binding.handlePopRoute();
      await sofa.tour.settle();
      expect(find.byType(CouchTestPage), findsNothing);
      expect(find.byType(TvTurn), findsOneWidget);
      expect(sofa.controls.r.turns.waiting, isTrue);
    },
    rounds: SampleRounds(found: sampleRound()),
  );

  testWidgets(
    'Back after finishing leaves the book and asks nothing again',
    (tester) => TvSofa.run(tester, (sofa) async {
      await sofa.open();
      final r = sofa.controls.r;
      await r.load(r.edition.chapters.length - 1, 0);
      await sofa.tour.settle();
      await finish(sofa, ReadingWay.page, Voice(tester));
      expect(r.turns.turn!.ending, isTrue);
      expect(chosen(sofa), 'Finish the book');
      await sofa.press(ok);
      await sofa.tour.settle();
      expect(find.byType(FinishedBook), findsOneWidget);
      await tester.binding.handlePopRoute();
      await sofa.tour.settle();
      expect(find.byType(FinishedBook), findsNothing);
      expect(find.byType(TvTurn), findsNothing);
      expect(find.byType(ReadingPage), findsNothing);
    }),
  );

  testWidgets('Finish the book answers at once while the place is still kept', (
    tester,
  ) async {
    final held = Completer<void>();
    await TvSofa.run(
      tester,
      (sofa) async {
        await sofa.open();
        final r = sofa.controls.r;
        await r.load(r.edition.chapters.length - 1, 0);
        await sofa.tour.settle();
        slow = held;
        await finish(sofa, ReadingWay.page, Voice(tester));
        expect(waited, isPositive);
        await sofa.press(ok);
        await sofa.tour.settle();
        expect(find.byType(FinishedBook), findsOneWidget);
        held.complete();
        slow = null;
        await sofa.tour.settle();
        expect(find.byType(FinishedBook), findsOneWidget);
      },
      replies: {
        '*': (http.BaseRequest asked) async {
          if (asked.method != 'GET' && asked.url.path.endsWith('/progress')) {
            if (slow != null) waited++;
            await slow?.future;
          }
          return null;
        },
      },
    );
  });

  testWidgets(
    'a new turn in place of the last one still answers OK',
    (tester) => TvSofa.run(tester, (sofa) async {
      await sofa.open();
      await finish(sofa, ReadingWay.page, Voice(tester));
      final stage = sofa.controls.r.turns;
      final turn = stage.turn!;
      final left = <TurnChoice>[];
      stage
        ..clear()
        ..show(
          FocusTurn(
            title: turn.title,
            section: turn.section,
            lengths: turn.lengths,
            ending: true,
          ),
          TurnActs(advance: () async => false, begin: () {}, leave: left.add),
        );
      await sofa.tour.settle();
      await sofa.press(ok);
      expect(left, [TurnChoice.proceed]);
    }),
  );

  turn('the largest text fits', ReadingWay.page, (sofa) async {
    await sofa.press(right);
    expect(sofa.tester.takeException(), isNull);
  }, textScale: 2);
}
