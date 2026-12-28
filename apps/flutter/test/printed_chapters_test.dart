import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/discovery.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/domain/page_numbers.dart';
import 'package:wordperch_playground/domain/reading_pace.dart';
import 'package:wordperch_playground/reader/book_overview.dart';
import 'package:wordperch_playground/reader/book_sections.dart';
import 'package:wordperch_playground/reader/chapter_reading.dart';
import 'package:wordperch_playground/reader/front/couch/chapter_place.dart';
import 'package:wordperch_playground/reader/front/couch/chapters.dart';
import 'package:wordperch_playground/reader/front/home_opening.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_spot.dart';

import 'support/phone_tour.dart';
import 'support/printed_books.dart';

Details _details(
  PrintedBook book, {
  int percent = 40,
  int? chapter = 2,
  String? title,
  List<Map<String, dynamic>> notes = const [],
}) => Details.fromJson({
  'canRead': true,
  'book': {
    'id': 'tern',
    'title': 'The Tern',
    'library': 'Home',
    'chapter': chapter,
    'chapterTitle': title,
    'chapters': book.sections.length,
    'progressPercent': percent,
  },
  'sections': book.sections,
  'contents': book.contents,
  'notes': notes,
});

ReadingSpot _spot(CatalogBook book, String href, int offset) => ReadingSpot(
  book,
  ReadingWay.page,
  null,
  40,
  left: (href: href, offset: offset),
);

void main() {
  setUpAll(PhoneTour.loadFonts);
  const pace = ReadingPace(100);

  test('minutes left run to the end of the printed chapter', () {
    final printed = sharedBook.printed;
    expect(pace.remaining(sharedBook.sections, 'a', 600, printed), (
      chapter: 10,
      book: 10 + 24,
    ));
    expect(pace.remaining(sharedBook.sections, 'b', 100, printed).chapter, 4);
  });

  test('minutes left in a book of files stay as they were', () {
    final (:sections, :printed) = (
      sections: filedBook.sections,
      printed: filedBook.printed,
    );
    for (final offset in [0, 250, 999]) {
      expect(
        pace.remaining(sections, 'a', offset, printed),
        pace.remaining(sections, 'a', offset),
      );
    }
    expect(pace.remaining(sections, 'a', 500, printed), (chapter: 5, book: 25));
  });

  test('pages left can end inside a later file', () {
    final numbers = PageNumbers(
      lengths: const [1000, 1000],
      counts: const {0: 10, 1: 10},
      lettersPerPage: 100,
    );
    const here = (section: 0, index: 7);
    expect(numbers.leftUntil(here, (section: 1, index: 2)), 5);
    expect(numbers.leftUntil(here, numbers.lastBefore(1)), 2);
    expect(numbers.leftUntil(here, (section: 0, index: 6)), 0);
  });

  test('a book of files lists its files', () {
    final details = _details(filedBook, percent: 60);
    expect(
      [for (final one in details.chapters) (one['href'], one['chapter'])],
      [('a', 1), ('b', 2)],
    );
    expect(details.current, 1);
    expect(details.count, 2);
    expect(ChapterWindow(details).fraction, closeTo(.2, .001));
    final place = ChapterPlace.of(details, _spot(details.book, 'b', 400))!;
    expect((place.at, place.gone), (1, .4));
  });

  test('a list says the printed number and never counts the files', () {
    Details listed(List<String> titles) => Details.fromJson({
      'canRead': true,
      'book': {'id': 'b', 'title': 'Shores', 'library': 'Home', 'chapter': 3},
      'sections': [
        for (final (i, title) in titles.indexed)
          {'href': 'f$i', 'chapter': i + 1, 'length': 1000, 'title': title},
      ],
      'contents': [
        for (final (i, title) in titles.indexed)
          {'href': 'f$i', 'offset': 0, 'depth': 0, 'title': title},
      ],
    });
    final numbered = listed([
      'Historical Sketch',
      'Introduction',
      'CHAPTER I. TIDES',
      'CHAPTER II. WINDS',
    ]);
    expect(
      [for (final one in numbered.chapters) (one['chapter'], one['title'])],
      [(1, 'TIDES'), (2, 'WINDS')],
    );
    final named = listed(['The Tern', 'Low Water', 'The Bell']);
    expect(
      [for (final one in named.chapters) (one['chapter'], one['title'])],
      [(null, 'The Tern'), (null, 'Low Water'), (null, 'The Bell')],
    );
    expect(named.current, 2);
  });

  test('a book of shared files lists its printed chapters', () {
    final details = _details(
      sharedBook,
      title: 'She rowed at dusk. CHAPTER II.',
      notes: [
        {'href': 'a#650'},
        {'href': 'b#100'},
        {'href': 'b#900'},
      ],
    );
    expect(
      [
        for (final one in details.chapters)
          (one['href'], one['chapter'], one['title'], one['notes']),
      ],
      [('a#200', 1, '', 0), ('a#600', 2, '', 2), ('b#300', 3, 'The Tern', 1)],
    );
    expect(details.current, 1);
    expect(details.count, 3);
    expect(ChapterWindow(details).fraction, closeTo(600 / 700, .001));
  });

  test('the place on this device says which chapter is current', () {
    final details = _details(sharedBook);
    final place = ChapterPlace.of(details, _spot(details.book, 'b', 299))!;
    expect(place.at, 1);
    expect(place.gone, closeTo(699 / 700, .001));
    expect(ChapterPlace.of(details, _spot(details.book, 'b', 300))?.at, 2);
  });

  test('without a title the share read finds the chapter', () {
    expect(_details(sharedBook, percent: 30).current, 1);
    expect(_details(sharedBook, percent: 60).current, 2);
    expect(_details(sharedBook, percent: 0, chapter: null).current, -1);
  });

  test('parts gather the printed chapters that begin in them', () {
    final book = PrintedBook(sharedBook.sections, const [
      {'title': 'Part One', 'href': 'a', 'offset': 0, 'depth': 0},
      {'title': 'Chapter 1', 'href': 'a', 'offset': 0, 'depth': 1},
      {'title': 'Chapter 2', 'href': 'a', 'offset': 500, 'depth': 1},
      {'title': 'Part Two', 'href': 'b', 'offset': 400, 'depth': 0},
      {'title': 'Chapter 3', 'href': 'b', 'offset': 400, 'depth': 1},
      {'title': 'Chapter 4', 'href': 'b', 'offset': 800, 'depth': 1},
    ]);
    expect(partsOf(_details(book)), [
      (title: 'Part One', first: 0, last: 1),
      (title: 'Part Two', first: 2, last: 3),
    ]);
  });

  testWidgets('Home says the printed chapter and its minutes', (tester) async {
    CatalogBook book(int? chapter, [String? title]) => CatalogBook.fromJson({
      'id': 'tern',
      'title': 'The Tern',
      'library': 'Home',
      'chapter': ?chapter,
      'chapters': 17,
      'chapterTitle': title,
      'chapterWordsLeft': 2000,
      'progressPercent': 35,
    });
    late BuildContext context;
    await tester.pumpWidget(
      MaterialApp(
        home: Builder(
          builder: (found) {
            context = found;
            return const SizedBox();
          },
        ),
      ),
    );
    String said(CatalogBook book) =>
        HomeOpening.standing(context, book, null).first;
    expect(said(book(7)), isNot(contains('7')));
    expect(said(book(7, 'Chapter 7')), 'Chapter 7');
    expect(said(book(7, 'The Tern')), 'The Tern');
    expect(said(book(24, 'CHAPTER XXIV.')), 'Chapter 24');
    expect(said(book(null, 'Prologue')), 'Prologue');
  });

  testWidgets('Page and Focus count to the next heading', (tester) async {
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      await tour.visit(['book', 'test']);
      await tour.settle(20);
      await tour.tapStarting('Resume');
      await tour.settle(40);
      final r = tester.widget<PageBody>(find.byType(PageBody)).reader;
      r.sections = [
        for (final one in r.sections)
          {...one, 'length': r.edition.lengthOf(one['href'] as String)},
      ];
      final file = r.remaining, focus = r.focusLeft();
      final end = r.text.length * 3 ~/ 4;
      r.contents = [
        {'title': 'Chapter 1', 'href': r.href, 'offset': 0, 'depth': 0},
        {'title': 'Chapter 2', 'href': r.href, 'offset': end, 'depth': 0},
      ];
      expect(r.printed, isNotNull);
      expect(r.remaining.chapter, lessThanOrEqualTo(file.chapter!));
      expect(r.focusLeft(), lessThan(focus));
      expect(r.focusLeft(), greaterThan(Duration.zero));
      r.contents = [
        {'title': 'Chapter 1', 'href': r.href, 'offset': 0, 'depth': 0},
      ];
      expect(r.printed, isNull);
      expect(r.remaining, file);
      expect(r.focusLeft(), focus);
    });
  });
}
