import 'dart:math';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/hyphen_rules.dart';
import 'package:wordperch_playground/reader/chapter_style.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/page_format.dart';
import 'package:wordperch_playground/reader/page_layout.dart';
import 'package:wordperch_playground/reader/page_shape.dart';
import 'package:wordperch_playground/reader/pages_ready.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_spot.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';

import 'support/phone_tour.dart';

const _words =
    'the harbourmaster remembered extraordinary correspondence beneath '
    'lanterns and nobody understood unfortunately considerable disappointment '
    'she a of in window neighbourhood carefully straightened umbrella it was';

String _chapter(int seed) {
  final random = Random(seed), words = _words.split(' ');
  String sentence() =>
      '${List.generate(4 + random.nextInt(18), (_) => words[random.nextInt(words.length)]).join(' ')}. ';
  return [
    'The Crossing',
    for (var i = 0; i < 26; i++)
      List.generate(1 + random.nextInt(9), (_) => sentence()).join().trim(),
    '* * *',
    for (var i = 0; i < 6; i++) sentence().trim(),
    List.generate(60, (_) => sentence()).join().trim(),
  ].join('\n\n');
}

PageLayout _layout(
  String source, {
  required double width,
  required double letters,
  required bool justify,
  bool shaped = true,
}) {
  final style = TextStyle(
    fontFamily: 'Newsreader',
    fontSize: letters,
    height: 1.38,
  );
  final strong = source.indexOf('neighbourhood');
  final markup = ChapterStyle(source, [
    {'kind': 'heading', 'level': 1, 'start': 0, 'end': 12},
    {'kind': 'emphasis', 'start': strong, 'end': strong + 40},
  ]);
  return PageLayout(
    source,
    style,
    TextScaler.noScaling,
    Size(width, 700),
    markup: markup,
    justify: justify,
    shape: !shaped
        ? null
        : PageShape(
            source: source,
            style: style,
            scaler: TextScaler.noScaling,
            width: width - 1,
            language: HyphenLanguage.english,
            spacing: (
              gap: 0.0,
              indent: 1.42,
              dropCaps: false,
              hyphens: true,
              justify: justify,
            ),
            markup: markup,
          ),
  );
}

Future<void> _quiet(PhoneTour tour, ReadingSpot spot) async {
  final ready = spot.ready!;
  for (var i = 0; i < 60; i++) {
    await tour.settle(3);
    final page = ready.pages.current;
    if (page != null && page.starts.last > ready.offset) break;
  }
  await tour.settle(3);
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (seed, width, letters, justify, shaped) in const [
    (1, 354.0, 21.0, false, true),
    (2, 354.0, 21.0, true, true),
    (3, 290.0, 27.0, false, true),
    (4, 525.0, 19.0, true, true),
    (5, 240.0, 38.0, true, true),
    (6, 354.0, 21.0, false, false),
  ]) {
    test(
      'pages prepared in steps break where pages made at once do: $seed',
      () {
        final source = _chapter(seed);
        PageLayout fresh() => _layout(
          source,
          width: width,
          letters: letters,
          justify: justify,
          shaped: shaped,
        );
        final whole = fresh();
        while (!whole.counted) {
          whole.countPage();
        }
        final marks = whole.shape?.hyphens(0, source.length);
        if (shaped) expect(marks, isNotEmpty);
        for (final columns in const [1, 2]) {
          for (final share in const [0.0, .4, .97, 1.0]) {
            final at = whole.near(share);
            final stepped = fresh();
            var steps = 0;
            while (!stepped.prepareStep(
              at,
              continuous: false,
              columns: columns,
            )) {
              steps++;
            }
            expect(steps, greaterThan(0));
            final before = stepped.starts.length;
            expect(
              stepped.page(at, columns: columns),
              whole.page(at, columns: columns),
            );
            expect(stepped.starts, hasLength(before));
            while (!stepped.counted) {
              stepped.countPage();
            }
            expect(stepped.starts, whole.starts);
            expect(stepped.shape?.hyphens(0, source.length), marks);
          }
        }
        final scrolled = fresh(), at = whole.near(.6);
        while (!scrolled.prepareStep(at, continuous: true)) {}
        expect(scrolled.geometry.position(at), whole.geometry.position(at));
      },
    );
  }

  for (final (name, screen, settings) in const [
    ('a phone', Size(402, 874), <String, String>{}),
    ('a phone on its side', Size(874, 402), <String, String>{}),
    ('a small phone', Size(360, 640), <String, String>{}),
    ('a scrolling phone', Size(402, 874), {'reader.layout': 'scroll'}),
    ('a tablet', Size(834, 1194), <String, String>{}),
    ('a computer', Size(1440, 900), <String, String>{}),
    ('a computer with two pages', Size(1440, 900), {'reader.columns': '2'}),
    ('a television', Size(1920, 1080), <String, String>{}),
    ('a television with one page', Size(1920, 1080), {'reader.columns': '1'}),
  ]) {
    testWidgets('$name opens on the pages that were prepared for it', (
      tester,
    ) async {
      await PhoneTour.run(
        tester,
        (tour) async {
          await tour.show(ReadingPage(tour.session, tour.book, null));
          await tour.settle(40);
          final body = find.byType(PageBody);
          final r = tester.widget<PageBody>(body).reader;
          final context = tester.element(find.byType(ReadingPage));
          expect(
            r.pages.current!.size,
            PagesReady.area(context, PageFormat(context, r)),
          );
        },
        screen: screen,
        novel: SampleNovel(),
        settings: settings,
        tv: name.startsWith('a television'),
      );
    });
  }

  for (final (name, screen) in const [
    ('a phone', Size(402, 874)),
    ('a tablet', Size(834, 1194)),
    ('a computer', Size(1440, 900)),
  ]) {
    testWidgets('$name has the pages ready before the last book is opened', (
      tester,
    ) async {
      await PhoneTour.run(tester, screen: screen, novel: SampleNovel(), (
        tour,
      ) async {
        final session = tour.session, book = tour.book;
        final body = find.byType(PageBody);
        await tour.show(ReadingPage(session, book, null));
        await tour.settle(40);
        final first = tester.widget<PageBody>(body).reader;
        first.seek(first.text.length * 3 ~/ 4);
        await tour.settle(4);
        final spot = ReadingSpot.saved(book, first);
        final shown = first.pages.current!.page(first.offset);
        tester.state<NavigatorState>(find.byType(Navigator).first).pop();
        await tour.settle();
        expect(body, findsNothing);

        final pages = spot.ready!.pages..current = null;
        expect(session.readingSpot.value, isNot(spot));
        session.rememberReading(spot);
        await tour.settle(3);
        expect(pages.current, isNull);
        await _quiet(tour, spot);
        final prepared = pages.current!;
        final known = prepared.starts.length;
        expect(prepared.page(spot.ready!.offset), shown);
        expect(prepared.starts, hasLength(known));

        await tour.show(ReadingPage(session, book, null));
        await tour.settle(40);
        final again = tester.widget<PageBody>(body.first).reader;
        expect(again.pages.current, same(prepared));
      });
    });
  }

  testWidgets('pages prepared for one text size are not used for another', (
    tester,
  ) async {
    await PhoneTour.run(
      tester,
      screen: const Size(402, 874),
      novel: SampleNovel(),
      (tour) async {
        final session = tour.session, book = tour.book;
        final body = find.byType(PageBody);
        await tour.show(ReadingPage(session, book, null));
        await tour.settle(40);
        final first = tester.widget<PageBody>(body).reader;
        final spot = ReadingSpot.saved(book, first);
        tester.state<NavigatorState>(find.byType(Navigator).first).pop();
        await tour.settle();
        spot.ready!.pages.current = null;
        session.rememberReading(spot);
        await _quiet(tour, spot);
        final prepared = spot.ready!.pages.current!;
        tester.platformDispatcher.textScaleFactorTestValue = 1.4;
        addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
        await tour.settle();
        await tour.show(ReadingPage(session, book, null));
        await tour.settle(40);
        final again = tester.widget<PageBody>(body.first).reader;
        expect(again.pages.current, isNot(same(prepared)));
        expect(again.pages.current!.scaler, isNot(prepared.scaler));
      },
    );
  });

  testWidgets('a touch keeps the pages waiting until it is quiet again', (
    tester,
  ) async {
    await PhoneTour.run(
      tester,
      screen: const Size(402, 874),
      novel: SampleNovel(),
      (tour) async {
        final session = tour.session, book = tour.book;
        await tour.show(ReadingPage(session, book, null));
        await tour.settle(40);
        final spot = ReadingSpot.saved(
          book,
          tester.widget<PageBody>(find.byType(PageBody)).reader,
        );
        tester.state<NavigatorState>(find.byType(Navigator).first).pop();
        await tour.settle();
        final pages = spot.ready!.pages..current = null;
        session.rememberReading(spot);
        for (var i = 0; i < 8; i++) {
          await tour.settle(5);
          final hand = await tester.startGesture(const Offset(200, 300));
          await hand.up();
          expect(pages.current, isNull);
        }
        await _quiet(tour, spot);
        expect(pages.current, isNotNull);
      },
    );
  });
}
