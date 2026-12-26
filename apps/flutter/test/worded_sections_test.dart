import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/domain/worded_sections.dart';
import 'package:wordperch_playground/reader/chapter_surface.dart';
import 'package:wordperch_playground/reader/words_ahead.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';

import 'support/phone_tour.dart';

class _Pictured extends SampleNovel {
  static const covers = {0, 1, 4, 8};
  @override
  String text(String title) =>
      covers.contains(titles.indexOf(title)) ? '' : super.text(title);
}

WordedSections book(String sections) =>
    WordedSections(sections.length, (at) => sections[at] == 'w');

void main() {
  test('a picture opens on the next words, however many come first', () {
    expect(book('..ww').landing(0, 0), (2, 0));
    expect(book('.w').landing(1, 40), (1, 40));
  });

  test('going back over a picture lands at the end of the words before', () {
    expect(book('w..w').landing(2, -1), (0, -1));
    expect(book('.w').landing(0, -1), (1, 0));
  });

  test('a last picture goes back, and a book of pictures stays put', () {
    expect(book('ww.').landing(2, 0), (1, -1));
    expect(book('...').landing(1, 0), (1, 0));
    expect(book('ww.').after(1), isNull);
    expect(book('w.w').after(0), 2);
  });

  for (final (name, screen, tv) in [
    ('phone', const Size(393, 852), false),
    ('TV', const Size(1920, 1080), true),
  ]) {
    testWidgets('Focus and Listen pass over pictures on the $name', (t) async {
      await PhoneTour.run(
        t,
        (tour) async {
          await tour.visit(['reader', 'test']);
          await tour.settle();
          final r = t
              .widget<ChapterSurface>(find.byType(ChapterSurface).first)
              .reader;
          expect(r.section, 0);
          r.mode(true);
          await tour.settle();
          expect(r.section, 2);
          expect(r.text, isNotEmpty);
          await r.load(3, 0);
          expect(r.following, 5);
          await r.load(4, 0);
          expect(r.section, 5);
          await r.load(8, 0);
          expect((r.section, r.offset), (7, r.text.length));
          expect(r.following, isNull);
          r.mode(false);
          await r.load(0, 0);
          expect((r.section, r.text), (0, ''));
          r.listen();
          await tour.settle();
          expect(r.section, 2);
          expect(r.look.way, ReadingWay.listen);
        },
        screen: screen,
        tv: tv,
        novel: _Pictured(),
      );
    });
  }
}
