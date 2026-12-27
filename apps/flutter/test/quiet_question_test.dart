import 'dart:async';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/quiet_questions.dart';
import 'package:wordperch_playground/domain/catch_up.dart' show BookLine;
import 'package:wordperch_playground/domain/quiet_question.dart';
import 'package:wordperch_playground/reader/chapter_end.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/past_chapter.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';
import 'package:wordperch_playground/ui/press.dart';

import 'support/phone_tour.dart';
import 'support/return_page.dart';

const _asked = QuietAsk(
  'q1',
  1,
  'Jory won’t say who took the first map. Mara thinks he knows. What about '
      'you?',
  ['He knows', 'He doesn’t'],
);
const _back = QuietBack(
  'q0',
  1,
  thought: 'you thought Jory knew',
  words: 'So did Mara.',
  line: BookLine('“I drew it myself,” said Jory.', 3, href: 'b'),
);

class SampleQuiet implements QuietQuestions {
  SampleQuiet(this.line);
  final QuietLine? line;
  final told = <String>[];
  ApiFailure? fails;

  @override
  Future<QuietLine?> look(String book) async => line;

  Future<void> _tell(String what) async {
    if (fails case final fails?) throw fails;
    told.add(what);
  }

  @override
  Future<void> answer(String book, String question, int? choice) =>
      _tell('$question $choice');
  @override
  Future<void> shown(String book, String question, String operation) =>
      _tell('$question shown');
  @override
  Future<void> keepAsking({required bool on}) => _tell('asking $on');
}

const _pictures = String.fromEnvironment('PICTURES');

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> read(
    WidgetTester tester,
    SampleQuiet quiet,
    Future<void> Function(PhoneTour tour, ReadingSession r) body, {
    String appearance = 'DARK',
    double textScale = 1,
    String layout = 'pages',
    Size screen = const Size(402, 874),
  }) => PhoneTour.run(
    tester,
    (tour) async {
      tour.session.quietQuestions = quiet;
      await tour.show(ReadingPage(tour.session, tour.book, null));
      await tour.settle(40);
      final r = tester.widget<PageBody>(find.byType(PageBody)).reader;
      await body(tour, r);
    },
    screen: screen,
    novel: SampleNovel(),
    appearance: appearance,
    textScale: textScale,
    settings: {'reader.turn': 'slide', 'reader.layout': layout},
  );

  Future<void> toEnd(PhoneTour tour, ReadingSession r) async {
    r.seek(r.text.length - 1);
    await tour.settle(60);
  }

  Future<void> picture(PhoneTour tour, String name) async {
    if (_pictures.isNotEmpty) await tour.photograph('$_pictures/$name.png');
  }

  testWidgets('It waits under the chapter and counts once it was seen', (
    tester,
  ) async {
    final quiet = SampleQuiet(_asked);
    await read(tester, quiet, (tour, r) async {
      expect(find.text(_asked.words), findsNothing);
      expect(quiet.told, isEmpty);
      await toEnd(tour, r);
      await picture(tour, 'ask');
      expect(find.text(_asked.words), findsOneWidget);
      expect(quiet.told, ['q1 shown']);
      await tester.tap(find.text('He knows'));
      await tour.settle(20);
      await picture(tour, 'chosen');
      expect(quiet.told.last, 'q1 0');
    });
  });

  testWidgets('It never comes up while the book is read aloud', (tester) async {
    final quiet = SampleQuiet(_asked);
    await read(tester, quiet, (tour, r) async {
      await tour.tap('Reading mode');
      await tour.tap('Listen');
      await tour.settle(20);
      expect(r.listening, isTrue);
      await toEnd(tour, r);
      expect(find.text(_asked.words), findsNothing);
      expect(quiet.told, isEmpty);
      expect(r.listening, isTrue);
    });
  });

  for (final (screen, facing) in const [
    (Size(1440, 900), true),
    (Size(1920, 1080), true),
    (Size(1920, 1440), false),
  ]) {
    testWidgets('It finds room on two pages at $screen', (tester) async {
      final quiet = SampleQuiet(_asked);
      await read(tester, quiet, screen: screen, (tour, r) async {
        await toEnd(tour, r);
        await picture(tour, 'two-${screen.width}-${screen.height}');
        final words = tester.getRect(find.text(_asked.words));
        final middle =
            tester.view.physicalSize.width / tester.view.devicePixelRatio / 2;
        expect(words.left > middle, facing);
        expect(find.text('He knows').hitTestable(), findsOneWidget);
        expect(quiet.told, ['q1 shown']);
      });
    });
  }

  testWidgets('The same tap takes the answer back, the other changes it', (
    tester,
  ) async {
    final quiet = SampleQuiet(_asked);
    await read(tester, quiet, appearance: 'PAPER', (tour, r) async {
      await toEnd(tour, r);
      await picture(tour, 'light');
      await tester.tap(find.text('He doesn’t'));
      await tour.settle(20);
      expect(find.text('Stop asking'), findsNothing);
      await tester.tap(find.text('He doesn’t'));
      await tour.settle(20);
      expect(find.text('Stop asking'), findsOneWidget);
      await tester.tap(find.text('He knows'));
      await tour.settle(20);
      await tester.tap(find.text('He doesn’t'));
      await tour.settle(20);
      expect(quiet.told, ['q1 shown', 'q1 1', 'q1 null', 'q1 0', 'q1 1']);
    });
  });

  testWidgets('Stop asking can be undone', (tester) async {
    final quiet = SampleQuiet(_asked);
    await read(tester, quiet, (tour, r) async {
      await toEnd(tour, r);
      await tester.tap(find.text('Stop asking'));
      await tour.settle(20);
      await picture(tour, 'stopped');
      expect(find.text(_asked.words), findsNothing);
      await tester.tap(find.text('Undo'));
      await tour.settle(20);
      expect(find.text(_asked.words), findsOneWidget);
      expect(quiet.told, ['q1 shown', 'asking false', 'asking true']);
    });
  });

  testWidgets('What came of it opens its passage', (tester) async {
    final quiet = SampleQuiet(_back);
    await read(tester, quiet, (tour, r) async {
      await r.load(2, 0);
      await toEnd(tour, r);
      await picture(tour, 'back');
      expect(
        find.text('After The Crossing you thought Jory knew. So did Mara.'),
        findsOneWidget,
      );
      expect(quiet.told, ['q0 shown']);
      await tester.tap(find.text(_back.line.words));
      await tour.settle(60);
      expect(r.href, 'b');
    });
  });

  testWidgets(
    'At a later chapter it says which one it means, and stays there',
    (tester) async {
      final quiet = SampleQuiet(_asked);
      await read(tester, quiet, (tour, r) async {
        await r.load(1, 0);
        await toEnd(tour, r);
        await picture(tour, 'later');
        expect(find.text('About The Crossing'), findsOneWidget);
        await r.load(2, 0);
        await toEnd(tour, r);
        expect(find.text(_asked.words), findsNothing);
        await r.load(1, 0);
        await toEnd(tour, r);
        expect(find.text(_asked.words), findsOneWidget);
        expect(quiet.told, ['q1 shown']);
      });
    },
  );

  testWidgets('Its taps never turn the page, and the page still turns', (
    tester,
  ) async {
    final quiet = SampleQuiet(_asked);
    await read(tester, quiet, (tour, r) async {
      await toEnd(tour, r);
      final at = r.offset;
      await tester.tapAt(tester.getCenter(find.text('Stop asking')));
      await tour.settle(20);
      expect((r.section, r.offset), (0, at));
      await tester.tapAt(const Offset(380, 640));
      await tour.settle(60);
      expect(r.section, 1);
    });
  });

  testWidgets('At the very edge the page turns even over a button', (
    tester,
  ) async {
    final quiet = SampleQuiet(_asked);
    await read(tester, quiet, (tour, r) async {
      await toEnd(tour, r);
      for (final choice in _asked.choices) {
        final button = find.ancestor(
          of: find.text(choice),
          matching: find.byType(Press),
        );
        expect(tester.getSize(button.first).height, greaterThanOrEqualTo(44));
      }
      final button = find.ancestor(
        of: find.text('He knows'),
        matching: find.byType(Press),
      );
      final edge =
          tester.getRect(button.first).centerLeft + const Offset(12, 0);
      expect(edge.dx, lessThan(tester.getRect(find.text('He knows')).left));
      final at = r.offset;
      await tester.tapAt(edge);
      await tour.settle(60);
      expect(quiet.told, ['q1 shown']);
      expect((r.section, r.offset), isNot((0, at)));
    });
  });

  testWidgets('It is read out after the last line, and not on other pages', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    final quiet = SampleQuiet(_asked);
    await read(tester, quiet, (tour, r) async {
      List<String> heard() => [
        for (final node in tester.semantics.simulatedAccessibilityTraversal())
          '${node.label}${node.value}',
      ];
      await toEnd(tour, r);
      final order = heard();
      final last = order.indexWhere((said) => said.contains('at her feet'));
      final question = order.indexOf(_asked.words);
      expect(last, greaterThanOrEqualTo(0));
      expect(question, last + 1);
      expect(order.sublist(question + 1, question + 4), [
        'He knows',
        'He doesn’t',
        'Stop asking',
      ]);
      await tester.tapAt(const Offset(380, 640));
      await tour.settle(60);
      expect(r.section, 1);
      expect(heard(), isNot(contains(_asked.words)));
    });
    handle.dispose();
  });

  Future<void> looksBack(
    PhoneTour tour,
    ReadingSession r, [
    PastChapter past = const PastChapter(
      1,
      title: 'The Crossing',
      at: ('a', 0),
    ),
  ]) async {
    final page = find.byType(ReadingPage), context = tour.tester.element(page);
    final open = tour.tester.widget<ReadingPage>(page);
    unawaited(lookBack(context, open.session, open.book, r, past));
    await tour.settle(80);
  }

  testWidgets('With large letters it waits at the top of Look back', (
    tester,
  ) async {
    final quiet = SampleQuiet(_asked);
    await read(tester, quiet, textScale: 3.1, (tour, r) async {
      await toEnd(tour, r);
      expect(quiet.told, isEmpty);
      await looksBack(tour, r);
      await picture(tour, 'look-back-large');
      expect(find.text(_asked.words), findsOneWidget);
      expect(quiet.told, ['q1 shown']);
    });
  });

  testWidgets('In Look back it is asked once and can be answered', (
    tester,
  ) async {
    final quiet = SampleQuiet(_asked);
    await read(tester, quiet, (tour, r) async {
      await looksBack(tour, r);
      await picture(tour, 'look-back');
      expect(find.textContaining('About'), findsNothing);
      await tester.tap(find.text('He knows'));
      await tour.settle(20);
      expect(quiet.told, ['q1 shown', 'q1 0']);
      await tour.tap('Back');
      await tour.settle(40);
      await toEnd(tour, r);
      expect(find.text(_asked.words), findsNothing);
    });
  });

  testWidgets('In another chapter’s Look back it says which one it means', (
    tester,
  ) async {
    final quiet = SampleQuiet(_back);
    await read(tester, quiet, (tour, r) async {
      await looksBack(tour, r, const PastChapter(3, title: 'Salt and Ink'));
      await picture(tour, 'look-back-later');
      expect(
        find.text('After The Crossing you thought Jory knew. So did Mara.'),
        findsOneWidget,
      );
      await tester.tap(find.text(_back.line.words));
      await tour.settle(80);
      expect(r.href, 'b');
    });
  });

  testWidgets('Seen on the page, it isn’t in Look back', (tester) async {
    final quiet = SampleQuiet(_asked);
    await read(tester, quiet, (tour, r) async {
      await toEnd(tour, r);
      expect(quiet.told, ['q1 shown']);
      await looksBack(tour, r);
      expect(find.text(_asked.words).hitTestable(), findsNothing);
    });
  });

  testWidgets('An answer that wasn’t kept is not shown as given', (
    tester,
  ) async {
    final quiet = SampleQuiet(_asked);
    await read(tester, quiet, (tour, r) async {
      await toEnd(tour, r);
      quiet.fails = const ApiFailure(503, 'busy');
      await tester.tap(find.text('He knows'));
      await tour.settle(20);
      expect(find.text('Stop asking'), findsOneWidget);
      expect(find.text('That couldn’t be saved. Try again.'), findsOneWidget);
      quiet.fails = const ApiFailure(404, 'not_found');
      await tester.tap(find.text('He knows'));
      await tour.settle(20);
      expect(find.text(_asked.words), findsNothing);
    });
  });

  for (final scale in [1.0, 1.6, 3.1]) {
    testWidgets('It is whole or not there at all, at $scale', (tester) async {
      final quiet = SampleQuiet(_asked);
      await read(tester, quiet, textScale: scale, (tour, r) async {
        var shown = 0;
        for (var section = 0; section < 8; section++) {
          await r.load(section, 0);
          r.seek(r.text.length - 1);
          await tour.settle(6);
          expect(tester.takeException(), isNull);
          final question = find.text(_asked.words).hitTestable();
          if (question.evaluate().isEmpty) continue;
          shown++;
          await picture(tour, 'scale-$scale-$section');
          final stop = tester.getRect(find.text('Stop asking').last);
          expect(stop.bottom, lessThan(874 - 60));
        }
        expect(shown, switch (scale) {
          1 => 7,
          1.6 => 1,
          _ => 0,
        });
        expect(quiet.told, isEmpty);
      });
    });
  }

  testWidgets('While scrolling it counts only when it is in view', (
    tester,
  ) async {
    final quiet = SampleQuiet(_asked);
    await read(tester, quiet, layout: 'scroll', (tour, r) async {
      await tour.settle(120);
      expect(quiet.told, isEmpty);
      for (var i = 0; i < 12 && quiet.told.isEmpty; i++) {
        await tester.dragFrom(const Offset(200, 600), const Offset(0, -260));
        await tour.settle(80);
      }
      await picture(tour, 'scroll');
      expect(quiet.told, ['q1 shown']);
      final question = tester.getRect(find.text(_asked.words));
      expect(question.top, greaterThan(0));
      expect(question.bottom, lessThan(874));
    });
  });

  for (final (days, shown) in [(1, true), (43, false)]) {
    testWidgets('After $days days away it is ${shown ? '' : 'not '}asked', (
      tester,
    ) async {
      final quiet = SampleQuiet(_asked);
      await returning(
        tester,
        SampleReturns(away: Duration(days: days)),
        quiet: quiet,
        (tour, r) async {
          if (!shown) {
            await tour.tap('Read on');
            await tour.settle(60);
          }
          await toEnd(tour, r);
          expect(
            find.text(_asked.words),
            shown ? findsOneWidget : findsNothing,
          );
          expect(quiet.told, shown ? ['q1 shown'] : isEmpty);
        },
      );
    });
  }
}
