import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/domain/returning.dart';
import 'package:wordperch_playground/reader/previously/open.dart';
import 'package:wordperch_playground/reader/previously/page.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/tv/said.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';

import 'support/phone_tour.dart';
import 'support/reads_aloud.dart';
import 'support/return_page.dart';
import 'support/tv_sofa.dart';

const ok = LogicalKeyboardKey.select;
const right = LogicalKeyboardKey.arrowRight;
const back = LogicalKeyboardKey.escape;
const _stop = 'In the kitchen the kettle was still warm.';

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> previously(
    WidgetTester tester,
    SampleReturns returns,
    Future<void> Function(TvSofa sofa, Voice voice) body, {
    bool works = true,
    double textScale = 1,
    Map<String, Object> replies = const {},
  }) async {
    final voice = Voice(tester)..works = works;
    await TvSofa.run(
      tester,
      novel: SampleNovel(place: SampleNovel.near(7, _stop)),
      textScale: textScale,
      replies: replies,
      (sofa) async {
        sofa.session.catchUps = returns;
        openCatchUp(sofa.session, sofa.tour.book);
        await sofa.tour.settle(6);
        await body(sofa, voice);
      },
    );
  }

  final page = find.byType(PreviouslyPage);
  Finder shows(String words) => find.descendant(
    of: page,
    matching: find.textContaining(words, findRichText: true),
  );

  bool litAt(String words) =>
      Focus.of(find.text(words).evaluate().single).hasPrimaryFocus;

  SampleReturns written() => SampleReturns(
    away: const Duration(days: 30),
    answer: CatchUpAnswer.ready,
  );

  testWidgets(
    'the title comes first, then a line at a time, spoken, then the chapter',
    (tester) async {
      await previously(tester, written(), (sofa, voice) async {
        expect(shows('Previously'), findsOneWidget);
        expect(voice.said, isEmpty);
        await sofa.tour.settle(40);
        expect(shows('Mara finds a door under the landing'), findsOneWidget);
        expect(voice.said, hasLength(1));
        final place = sofa.controls.now;
        for (var i = 0; i < 12 && page.evaluate().isNotEmpty; i++) {
          await voice.done();
          final said = voice.said.length;
          for (var n = 0; n < 40 && voice.said.length == said; n++) {
            await sofa.tour.settle(2);
          }
          await voice.word(0, 1);
          await sofa.tour.settle(10);
        }
        expect(page, findsNothing);
        expect(voice.said.length, inInclusiveRange(2, 6));
        expect(sofa.controls.way, ReadingWay.listen);
        expect(sofa.controls.playing, isTrue);
        expect(sofa.controls.now.offset, place.offset);
        expect(sofa.controls.now.section, place.section);
      });
    },
  );

  testWidgets('a voice that wakes slowly never holds up a line', (
    tester,
  ) async {
    await previously(tester, written(), (sofa, voice) async {
      await sofa.tour.settle(40);
      final first = voice.said.single;
      await sofa.tour.settle(180);
      expect(voice.said.toSet().length, greaterThan(1));
      expect(voice.said.last, isNot(first));
      for (var i = 0; i < 40 && page.evaluate().isNotEmpty; i++) {
        await sofa.tour.settle(40);
      }
      expect(page, findsNothing);
      expect(sofa.controls.way, ReadingWay.listen);
      expect(sofa.controls.playing, isTrue);
      expect(find.text('Getting the voice ready…'), findsOneWidget);
      await voice.word(0, 3);
      await sofa.tour.settle(4);
      expect(find.text('Getting the voice ready…'), findsNothing);
    });
  });

  testWidgets('no line comes from after the place', (tester) async {
    await previously(tester, written(), (sofa, voice) async {
      await sofa.tour.settle(40);
      final r = sofa.controls.r;
      while (page.evaluate().isNotEmpty) {
        await voice.done();
        await sofa.tour.settle(80);
      }
      for (final words in voice.said.take(voice.said.length - 1)) {
        final here = r.text.indexOf(words);
        if (here >= 0) expect(here + words.length, lessThanOrEqualTo(r.offset));
      }
    });
  });

  testWidgets('Right skips a line, Left goes back, OK goes to the chapter', (
    tester,
  ) async {
    await previously(tester, written(), (sofa, voice) async {
      await sofa.tour.settle(40);
      await sofa.press(right);
      await sofa.tour.settle(8);
      expect(shows('Mara has the second map, and Jory'), findsOneWidget);
      await sofa.press(LogicalKeyboardKey.arrowLeft);
      await sofa.tour.settle(8);
      expect(shows('Mara finds a door'), findsOneWidget);
      await sofa.press(ok);
      await sofa.tour.settle();
      expect(page, findsNothing);
      expect(sofa.controls.playing, isTrue);
      await sofa.press(ok);
      expect(sofa.controls.playing, isFalse);
    });
  });

  testWidgets('trying again after a lost connection still tells the recap', (
    tester,
  ) async {
    var reached = false;
    await previously(
      tester,
      written(),
      replies: {
        '*': (http.BaseRequest request) async {
          if (!reached && request.url.path.endsWith('/open')) {
            await Future<void>.delayed(const Duration(seconds: 1));
            throw http.ClientException('no route', request.url);
          }
          return null;
        },
      },
      (sofa, voice) async {
        await sofa.tour.settle(20);
        expect(page, findsNothing);
        expect(find.text('Try again'), findsOneWidget);
        expect(litAt('Try again'), isTrue);
        await sofa.press(ok);
        await sofa.tour.settle(20);
        expect(page, findsNothing);
        expect(find.text('Try again'), findsOneWidget);
        expect(litAt('Try again'), isTrue);
        reached = true;
        await sofa.press(ok);
        await sofa.tour.settle(40);
        expect(page, findsOneWidget);
        expect(find.text('Try again'), findsNothing);
        await sofa.press(ok);
        await sofa.tour.settle(10);
        expect(page, findsNothing);
        expect(find.byType(ReadingPage), findsOneWidget);
      },
    );
  });

  testWidgets('Back leaves a book that could not be opened', (tester) async {
    await previously(
      tester,
      written(),
      replies: {
        '*': (http.BaseRequest request) => request.url.path.endsWith('/open')
            ? throw http.ClientException('no route', request.url)
            : null,
      },
      (sofa, voice) async {
        await sofa.tour.settle(20);
        expect(find.text('Try again'), findsOneWidget);
        await tester.binding.handlePopRoute();
        await sofa.tour.settle(20);
        expect(find.byType(ReadingPage), findsNothing);
      },
    );
  });

  testWidgets('Back returns to where it was pressed and moves no place', (
    tester,
  ) async {
    await previously(tester, written(), (sofa, voice) async {
      await sofa.tour.settle(40);
      await sofa.press(back);
      await sofa.tour.settle();
      expect(page, findsNothing);
      expect(find.byType(ReadingPage), findsNothing);
      final said = voice.said.length;
      await sofa.tour.settle(80);
      expect(voice.said, hasLength(said));
    });
  });

  testWidgets('without a voice it is read in silence and ends in Focus', (
    tester,
  ) async {
    await previously(tester, written(), works: false, (sofa, voice) async {
      for (var i = 0; i < 40 && page.evaluate().isNotEmpty; i++) {
        await sofa.tour.settle(30);
      }
      expect(page, findsNothing);
      expect(voice.said, hasLength(1));
      expect(sofa.controls.way, ReadingWay.focus);
    });
  });

  testWidgets(
    'the recap is asked for only here, and a slow one is not awaited for ever',
    (tester) async {
      final returns = SampleReturns(away: const Duration(days: 30))
        ..writing = Completer();
      await previously(tester, returns, (sofa, voice) async {
        await sofa.tour.settle(40);
        expect(returns.asked, hasLength(1));
        for (var i = 0; i < 40 && voice.said.isEmpty; i++) {
          await sofa.tour.settle(10);
        }
        expect(voice.said, isNotEmpty);
        await sofa.press(back);
      });
    },
  );

  testWidgets('a sentence of any length and size is drawn', (tester) async {
    for (var letters = 20; letters < 700; letters += 20) {
      for (final scale in [1.0, 1.4, 2.0]) {
        await tester.pumpWidget(
          MediaQuery(
            data: MediaQueryData(textScaler: TextScaler.linear(scale)),
            child: Directionality(
              textDirection: TextDirection.ltr,
              child: TvSaid(letters, 'word ' * (letters ~/ 5)),
            ),
          ),
        );
        expect(tester.takeException(), isNull, reason: '$letters at $scale');
      }
    }
  });

  testWidgets('it all stays on the screen with the largest text', (
    tester,
  ) async {
    await previously(tester, written(), textScale: 2, (sofa, voice) async {
      for (var i = 0; i < 6 && page.evaluate().isNotEmpty; i++) {
        await sofa.tour.settle(30);
        expect(tester.takeException(), isNull);
        await sofa.press(right);
      }
    });
  });
}
