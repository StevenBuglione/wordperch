import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/listening/heard_book.dart';
import 'package:wordperch_playground/reader/listening/heard_page.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/tv/two_places.dart';
import 'package:wordperch_playground/reader/workspace.dart';
import 'package:wordperch_playground/ui/couch/button.dart';

import 'support/couch.dart';
import 'support/phone_tour.dart';
import 'support/recording.dart';
import 'support/tv_sofa.dart';

const _w = ReaderStrings('en');
const _select = LogicalKeyboardKey.select;

void main() {
  setUpAll(PhoneTour.loadFonts);

  void sofa(
    String name,
    Recording Function() make,
    Future<void> Function(TvSofa sofa, Recording book) body,
  ) => testWidgets(
    name,
    (tester) => TvSofa.run(tester, (sofa) async {
      final session =
          (tester.state(find.byType(Workspace)) as dynamic).session
              as LibrarySession;
      final book = make();
      session.playRecording!(book);
      await sofa.tour.settle(20);
      expect(find.byType(HeardPage), findsOneWidget);
      await body(sofa, book);
    }),
  );

  Recording named() => Recording(names: const ['Harbour', 'Open sea', 'Lights'])
    ..chapterHere = 0
    ..playing = true;

  Future<void> meet(
    TvSofa sofa,
    Recording book, {
    int? chapter,
    Duration? gone,
    bool begun = false,
  }) async {
    book.furtherOn(
      'Kitchen iPad',
      chapter: chapter,
      gone: gone,
      begun: begun,
      at: DateTime.now().subtract(const Duration(minutes: 6, seconds: 5)),
    );
    await sofa.tour.settle(12);
    expect(find.byType(TwoPlaces), findsOneWidget);
    expect(book.playing, isFalse);
  }

  Future<void> back(TvSofa sofa) async {
    await sofa.tester.binding.handlePopRoute();
    await sofa.tour.settle(20);
  }

  sofa('the card names the chapter, and Back soon after returns', named, (
    sofa,
    book,
  ) async {
    await meet(sofa, book, chapter: 2);
    expect(find.text('Kitchen iPad is further on'), findsOneWidget);
    expect(find.text('Lights · 6 min ago'), findsOneWidget);
    expect(Couch(sofa.tester).lit, [_w.readerChromeGoThere]);
    await sofa.press(_select);
    await sofa.tour.settle(12);
    expect(book.asked, ['there']);
    expect(book.playing, isTrue);
    expect(find.text(_w.tvPlaceBackReturns), findsOneWidget);
    await back(sofa);
    expect(book.asked, ['there', 'back']);
    expect(find.byType(HeardPage), findsOneWidget);
    await back(sofa);
    expect(find.byType(HeardPage), findsNothing);
  });

  sofa(
    'a file without a title is a part, and a printed number stays',
    () => Recording(names: const ['Harbour', null, 'Chapter 7'])
      ..chapterHere = 0
      ..playing = true,
    (sofa, book) async {
      await meet(sofa, book, chapter: 1);
      expect(find.text('Kitchen iPad is further on'), findsOneWidget);
      expect(find.text('Part 2 of 3 · 6 min ago'), findsOneWidget);
      await back(sofa);
      await meet(sofa, book, chapter: 2);
      expect(find.text('Kitchen iPad is in chapter 7'), findsOneWidget);
    },
  );

  sofa('a book started again is asked about until there is an answer', named, (
    sofa,
    book,
  ) async {
    await meet(sofa, book, chapter: 0, begun: true);
    expect(find.text('This book was started again'), findsOneWidget);
    await sofa.tester.pump(TwoPlaces.patience);
    await sofa.tour.settle(12);
    expect(find.byType(TwoPlaces), findsNothing);
    book.toggle();
    await sofa.tour.settle(12);
    expect(find.byType(TwoPlaces), findsOneWidget);
    expect(book.playing, isFalse);
    expect(book.asked, isEmpty);
    await sofa.press(_select);
    await sofa.tour.settle(12);
    expect(book.asked, ['there']);
  });

  sofa('ten seconds later Back leaves the page', named, (sofa, book) async {
    await meet(sofa, book, chapter: 2);
    await sofa.press(_select);
    await sofa.tester.pump(const Duration(seconds: 11));
    await back(sofa);
    expect(book.asked, ['there']);
    expect(find.byType(HeardPage), findsNothing);
  });

  sofa('Back on the card stays here', named, (sofa, book) async {
    await meet(sofa, book, chapter: 2);
    await back(sofa);
    expect(find.byType(TwoPlaces), findsNothing);
    expect(book.asked, ['here']);
    expect(book.playing, isTrue);
    expect(find.byType(HeardPage), findsOneWidget);
  });

  sofa(
    'without chapters the card says the time',
    () => Recording()..playing = true,
    (sofa, book) async {
      await meet(sofa, book, gone: const Duration(hours: 2, minutes: 13));
      expect(find.text('Kitchen iPad is at 2 h 13 min'), findsOneWidget);
      expect(find.text('6 min ago'), findsOneWidget);
    },
  );

  sofa(
    'a chapter that says its own number keeps it',
    () => Recording(names: const ['Prologue', 'Chapter 7: Lights'])
      ..chapterHere = 0
      ..playing = true,
    (sofa, book) async {
      await meet(sofa, book, chapter: 1);
      expect(find.text('Kitchen iPad is in chapter 7'), findsOneWidget);
    },
  );

  sofa('further on in the same chapter is only further on', named, (
    sofa,
    book,
  ) async {
    await meet(sofa, book, chapter: 0);
    expect(find.text('Kitchen iPad is further on'), findsOneWidget);
  });

  sofa('without an answer it waits, and playing on keeps this place', named, (
    sofa,
    book,
  ) async {
    await meet(sofa, book, chapter: 2);
    await sofa.tester.pump(const Duration(seconds: 21));
    await sofa.tour.settle(12);
    expect(find.byType(TwoPlaces), findsNothing);
    expect(book.asked, isEmpty);
    book.chooseRate(1.2);
    await sofa.tour.settle(12);
    expect(find.byType(TwoPlaces), findsNothing);
    book.toggle();
    await sofa.tour.settle(12);
    expect(find.byType(TwoPlaces), findsNothing);
    expect(book.asked, ['here']);
    expect(book.playing, isTrue);
  });

  Recording refused() => named()
    ..playing = false
    ..refusal = HeardRefusal.protected;

  sofa('a protected recording has one way on, and OK takes it', refused, (
    sofa,
    book,
  ) async {
    expect(find.byType(CouchButton).hitTestable(), findsOneWidget);
    expect(Couch(sofa.tester).lit, [_w.composerBackToBook]);
    await sofa.press(LogicalKeyboardKey.arrowDown);
    await sofa.press(LogicalKeyboardKey.arrowLeft);
    expect(Couch(sofa.tester).lit, [_w.composerBackToBook]);
    await sofa.press(_select);
    await sofa.tour.settle(20);
    expect(find.byType(HeardPage), findsNothing);
    expect(book.gone, isTrue);
  });

  sofa('with the text at hand it is read instead', refused, (sofa, book) async {
    book.written = CatalogBook.fromJson({
      'id': 'test',
      'title': 'The Night Ferry',
      'library': '1',
    });
    book.pause();
    await sofa.tour.settle(6);
    expect(Couch(sofa.tester).lit, [_w.listenReadInstead]);
    await sofa.press(_select);
    await sofa.tour.settle(40);
    expect(find.byType(HeardPage), findsNothing);
    expect(find.byType(ReadingPage), findsOneWidget);
    expect(book.gone, isTrue);
  });

  sofa('a recording found protected while open lights its way on', named, (
    sofa,
    book,
  ) async {
    book
      ..refusal = HeardRefusal.protected
      ..pause();
    await sofa.tour.settle(6);
    expect(Couch(sofa.tester).lit, [_w.composerBackToBook]);
  });
}
