import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/late_letters.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';

import 'support/phone_tour.dart';

class _WithoutItalics extends CachingAssetBundle {
  @override
  Future<ByteData> load(String key) async => key == 'FontManifest.json'
      ? ByteData.sublistView(utf8.encode('[]'))
      : ByteData(1);
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> read(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour, ReadingSession r) body, {
    Map<String, String> settings = const {},
  }) => PhoneTour.run(
    tester,
    (tour) async {
      await tour.show(ReadingPage(tour.session, tour.book, null));
      await tour.settle(40);
      await body(tour, tester.widget<PageBody>(find.byType(PageBody)).reader);
    },
    screen: const Size(402, 874),
    novel: SampleNovel(),
    settings: {'reader.turn': 'slide', 'reader.layout': 'pages', ...settings},
  );

  testWidgets('Every chapter knows its page, and turning agrees', (
    tester,
  ) async {
    await read(tester, (tour, r) async {
      final pages = r.numbered;
      expect(pages.numbers!.exact, isTrue);
      expect(pages.number, 1);
      expect(pages.pageOf(0), 1);
      final starts = [
        for (var i = 0; i < r.edition.chapters.length; i++) pages.pageOf(i)!,
      ];
      expect(starts, orderedEquals([...starts]..sort()));
      expect(starts.toSet(), hasLength(starts.length));

      await pages.open(starts[3] + 1);
      await tour.settle(20);
      expect(r.section, 3);
      expect(pages.number, starts[3] + 1);
      expect(pages.pageOf(3, r.offset), starts[3] + 1);
      expect(pages.pageOf(5, 1), starts[5]);

      expect(pages.numbers!.numberOf(pages.cameFrom!), 1);
      await pages.goBack();
      await tour.settle(20);
      expect((r.section, r.offset), (0, 0));
      expect(pages.cameFrom, isNull);
    });
  });

  testWidgets('Pages are measured again when the italics arrive', (
    tester,
  ) async {
    final late = LateLetters.here = LateLetters(
      bundle: _WithoutItalics(),
      moving: () => false,
      showing: () => false,
      add: (_, _) async {},
    );
    addTearDown(() => LateLetters.here = null);
    await read(tester, (tour, r) async {
      final pages = r.numbered, slanted = pages.format;
      expect(pages.numbers!.exact, isTrue);
      await pages.open(9);
      await tour.settle(20);
      final (section, offset) = (r.section, r.offset);
      expect(r.look.pageCounts, startsWith(slanted!));

      expect(await late.before('Newsreader'), isTrue);
      await tour.settle(1);
      expect(pages.format, isNot(slanted));
      await tour.settle(40);
      expect(pages.numbers!.exact, isTrue);
      expect(r.look.pageCounts, startsWith(pages.format!));
      expect((r.section, r.offset), (section, offset));
    });
  });

  testWidgets('Scroll and Slide count the same pages', (tester) async {
    int? total;
    for (final turn in ['slide', 'curl', 'fade', 'scroll']) {
      await read(
        tester,
        (tour, r) async {
          final numbers = r.numbered.numbers!;
          expect(numbers.exact, isTrue, reason: turn);
          expect(numbers.total, total ??= numbers.total, reason: turn);
        },
        settings: {
          'reader.turn': turn,
          'reader.layout': turn == 'scroll' ? 'scroll' : 'pages',
        },
      );
    }
  });
}
