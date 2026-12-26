import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/test_me.dart';
import 'package:wordperch_playground/reader/test_me/page.dart';
import 'package:wordperch_playground/reader/test_me/wheel.dart';
import 'package:wordperch_playground/speech/speech_input.dart';
import 'package:wordperch_playground/ui/catch_up/leaf.dart';

import 'support/phone_tour.dart';
import 'support/return_page.dart';
import 'support/test_rounds.dart';

class _Hearing implements SpeechInput {
  static String heard = 'She wants a home of her own.';
  @override
  final level = ValueNotifier<double>(0);
  @override
  final words = ValueNotifier('');
  @override
  Future<bool> available() async => true;
  @override
  Future<bool> start(VoidCallback ended) => Completer<bool>().future;
  @override
  Future<String> finish() async => heard;
  @override
  void cancel() {}
  @override
  void dispose() {}
}

Future<void> _open(
  WidgetTester tester,
  Future<void> Function(PhoneTour tour) body, {
  TestRound? round,
  SampleRounds? source,
  double textScale = 1,
  Size screen = const Size(402, 874),
  String appearance = 'DARK',
}) => PhoneTour.run(
  tester,
  screen: screen,
  textScale: textScale,
  appearance: appearance,
  (tour) async {
    await tour.show(
      TestPage(
        tour.session,
        tour.book,
        source ?? SampleRounds(),
        round ?? sampleRound(),
        reads: true,
      ),
    );
    await body(tour);
  },
);

Future<void> _tap(PhoneTour tour, String words, {int frames = 14}) async {
  await tour.tester.ensureVisible(find.text(words).last);
  await tour.tester.pump();
  await tour.tester.tap(find.text(words).last);
  await tour.settle(frames);
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets(
    'Who says it: the right name, and nothing to come back to',
    (tester) => _open(
      tester,
      round: sampleRound(round([novelVoice, plainWords])),
      (tour) async {
        await _tap(tour, 'Charlotte', frames: 34);
        expect(find.text('That’s it'), findsOneWidget);
        expect(find.textContaining('You said'), findsNothing);
        await _tap(tour, 'Next');
        expect(
          find.text('What happens in Chapter 22, in your own words?'),
          findsOneWidget,
        );
        await _tap(tour, 'Show me the passage');
        expect(find.text('In the book'), findsOneWidget);
        await _tap(tour, 'Done');
        expect(find.text('You know this part well'), findsOneWidget);
        await _tap(tour, 'Keep reading');
        expect(find.byType(TestPage), findsNothing);
      },
    ),
  );

  testWidgets(
    'A slide to another name chooses where the finger lifts',
    (tester) => _open(tester, (tour) async {
      final finger = await tester.startGesture(
        tester.getCenter(find.text('Jane')),
      );
      await tester.pump(const Duration(milliseconds: 60));
      await finger.moveTo(tester.getCenter(find.text('Charlotte')));
      await tester.pump(const Duration(milliseconds: 60));
      await finger.up();
      await tour.settle(34);
      expect(find.text('That’s it'), findsOneWidget);
    }),
  );

  testWidgets(
    'The chapter: slide the numbers, then tap',
    (tester) => _open(
      tester,
      round: sampleRound(round([novelPlace, plainWords])),
      (tour) async {
        final spoken = tester.ensureSemantics();
        String chapter() => tester
            .getSemantics(find.byType(WheelAnswer))
            .getSemanticsData()
            .value;
        expect(chapter(), 'Chapter 12');
        await tester.dragFrom(const Offset(300, 520), const Offset(-150, 0));
        await tour.settle();
        expect(chapter(), isNot('Chapter 12'));
        for (var i = 0; i < 30 && chapter() != 'Chapter 20'; i++) {
          tester.semantics.increase(
            find.semantics.byValue(RegExp(r'^Chapter \d+$')),
          );
          await tour.settle(6);
        }
        await tester.tapAt(const Offset(201, 480));
        await tour.settle(40);
        expect(find.text('That’s it'), findsOneWidget);
        expect(find.text('Chapter 20'), findsOneWidget);
        spoken.dispose();
      },
    ),
  );

  testWidgets(
    'What came first: tapped in order, the last falls in place',
    (tester) => _open(
      tester,
      round: sampleRound(round([novelOrder, plainWords])),
      (tour) async {
        expect(find.text('What came first?'), findsOneWidget);
        await _tap(tour, 'Wickham tells his side of the story', frames: 5);
        expect(find.text('And then?'), findsOneWidget);
        await _tap(tour, 'Mr. Collins proposes to Elizabeth', frames: 5);
        await _tap(tour, 'Elizabeth dances with Mr. Darcy', frames: 20);
        expect(find.text('Not quite'), findsOneWidget);
        expect(find.text('Chapter 16'), findsOneWidget);
        expect(find.text('Chapter 18 · You put it third'), findsOneWidget);
        expect(find.text('Chapter 19 · You put it second'), findsOneWidget);
      },
    ),
  );

  testWidgets(
    'Own words: said, read back, and judged',
    (tester) => runZoned(
      zoneValues: {SpeechInput: _Hearing.new},
      () => _open(
        tester,
        source: SampleRounds(),
        round: sampleRound(round([novelVoice, novelWords])),
        (tour) async {
          await _tap(tour, 'Charlotte', frames: 34);
          await _tap(tour, 'Next');
          await tester.tap(
            find.bySemanticsLabel('Say it in your own words').first,
          );
          await tour.settle(4);
          expect(find.text('Tap when you’re done'), findsOneWidget);
          await tester.tap(find.bySemanticsLabel('Tap when you’re done').first);
          await tour.settle();
          expect(find.text(_Hearing.heard), findsOneWidget);
          await _tap(tour, 'Check');
          expect(find.text('You covered'), findsOneWidget);
          expect(find.text('Left out'), findsOneWidget);
          await _tap(tour, 'Done');
          expect(find.text('Worth another look'), findsOneWidget);
        },
      ),
    ),
  );

  for (final (name, screen, scale) in [
    ('Large text', const Size(360, 740), 2.4),
    ('A phone on its side', const Size(874, 402), 1.0),
  ]) {
    testWidgets(
      '$name fits, with long names and long lines',
      (tester) => _open(
        tester,
        screen: screen,
        textScale: scale,
        round: sampleRound(scienceRound),
        appearance: 'PAPER',
        (tour) async {
          await tester.tap(find.text('Augustin Pyramus de Candolle'));
          await tour.settle(34);
          expect(
            find.text('You said Augustin Pyramus de Candolle'),
            findsOneWidget,
          );
          await _tap(tour, 'Next');
          await tester.tapAt(
            screen.width > screen.height
                ? const Offset(660, 190)
                : Offset(screen.width / 2, screen.height * .6),
          );
          await tour.settle(40);
          await _tap(tour, 'Next');
          expect(find.text('What came first?'), findsOneWidget);
        },
      ),
    );
  }

  testWidgets('With animations off every answer stands at once', (
    tester,
  ) async {
    tester.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(tester.platformDispatcher.clearAccessibilityFeaturesTestValue);
    await _open(tester, (tour) async {
      await tester.tap(find.text('Jane'));
      await tour.settle(2);
      expect(find.text('Not quite'), findsOneWidget);
      expect(find.text('Next'), findsOneWidget);
    });
  });

  testWidgets(
    'A screen reader hears the question, the names and the answer',
    (tester) => _open(tester, (tour) async {
      final spoken = tester.ensureSemantics();
      expect(find.bySemanticsLabel('Question 1 of 4'), findsOneWidget);
      expect(find.bySemanticsLabel('Who says this?'), findsOneWidget);
      tester.semantics.tap(find.semantics.byLabel('Charlotte'));
      await tour.settle(34);
      expect(find.bySemanticsLabel(RegExp('That’s it')), findsOneWidget);
      expect(
        find.bySemanticsLabel(RegExp('I see what you are feeling')),
        findsOneWidget,
      );
      spoken.dispose();
    }),
  );

  group('From the catch-up page', () {
    const away = Duration(days: 40);

    Map<String, dynamic> placed(Map<String, dynamic> question) => {
      ...question,
      'from': {...question['from'] as Map<String, dynamic>, 'href': 'c'},
    };
    final inBook = sampleRound(round([placed(novelVoice), placed(plainWords)]));
    Map<String, dynamic> unnumbered(Map<String, dynamic> question) => {
      ...question,
      'from': {...question['from'] as Map<String, dynamic>, 'chapter': 0},
    };
    final withoutNumbers = sampleRound({
      ...round([
        unnumbered(placed(novelVoice)),
        unnumbered({...placed(novelWords)}),
      ]),
      'chapters': const <Object>[],
    });

    testWidgets(
      'a missed line opens in the book',
      (tester) => returning(tester, SampleReturns(away: away), (tour, r) async {
        final before = r.href;
        await _tap(tour, 'Test me');
        await _tap(tour, 'Jane', frames: 34);
        await _tap(tour, 'Next');
        await _tap(tour, 'Show me the passage');
        await _tap(tour, 'Done');
        expect(r.href, before);
        await _tap(tour, '“I am not romantic, you know. I never was.”');
        await tour.settle(40);
        expect(find.byType(TestPage), findsNothing);
        expect(r.href, 'c');
      }, rounds: SampleRounds(found: inBook)),
    );

    testWidgets(
      'a missed line without a chapter still says that it opens',
      (tester) => returning(tester, SampleReturns(away: away), (tour, r) async {
        await _tap(tour, 'Test me');
        await _tap(tour, 'Jane', frames: 34);
        expect(find.textContaining('Chapter'), findsNothing);
        await _tap(tour, 'Next');
        await _tap(tour, 'Show me the passage');
        await _tap(tour, 'Done');
        await _tap(tour, 'Show me the passage', frames: 40);
        expect(find.byType(TestPage), findsNothing);
        expect(r.href, 'c');
      }, rounds: SampleRounds(found: withoutNumbers)),
    );

    testWidgets(
      'keeping on reading folds the page away and moves nothing',
      (tester) => returning(tester, SampleReturns(away: away), (tour, r) async {
        final before = r.href;
        await _tap(tour, 'Test me');
        await _tap(tour, 'Charlotte', frames: 34);
        await _tap(tour, 'Next');
        await _tap(tour, 'Show me the passage');
        await _tap(tour, 'Done');
        await _tap(tour, 'Keep reading', frames: 40);
        expect(find.byType(CatchUpLeaf), findsNothing);
        expect(r.href, before);
      }, rounds: SampleRounds(found: inBook)),
    );

    testWidgets(
      'a book with too few questions says nothing about it',
      (tester) => returning(tester, SampleReturns(away: away), (tour, r) async {
        expect(find.byType(CatchUpLeaf), findsOneWidget);
        expect(find.text('Test me'), findsNothing);
      }, rounds: SampleRounds()),
    );
  });
}
