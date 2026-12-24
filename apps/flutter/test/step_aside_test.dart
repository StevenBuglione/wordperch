import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/held_bar.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';

import 'support/evening.dart';
import 'support/kept_book.dart';
import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  final bar = find.byType(HeldBar).hitTestable();

  double shown(WidgetTester tester) =>
      GlassFade.of(tester.element(find.byType(HeldBar).first));

  Future<void> says(PhoneTour tour, LibrarySession session, String? book) {
    session.resumeShown.value = book;
    return tour.settle(24);
  }

  Future<void> photograph(PhoneTour tour, String name) async {
    final folder = Platform.environment['BOOK_PICTURES'];
    if (folder == null) return;
    await tour.loadPictures();
    await tour.photograph('$folder/$name.png');
  }

  testWidgets('the bar steps aside for its own book on Home', (tester) async {
    await evening(tester, (evening) async {
      final tour = evening.tour;
      await tester.binding.handlePopRoute();
      await tour.settle(20);
      final session = tour.session;
      final book = session.readingSpot.value!.book.id;
      final place = tester.getRect(bar);
      await photograph(tour, 'bar-there');

      await says(tour, session, 'another book');
      expect(bar, findsOneWidget);

      session.resumeShown.value = book;
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 130));
      expect(shown(tester), inExclusiveRange(0, 1));
      await tour.settle(24);
      expect(bar, findsNothing);
      await photograph(tour, 'bar-aside');

      await tour.tap('Library');
      await tour.settle(24);
      expect(bar, findsOneWidget);
      await tour.tap('Home');
      await says(tour, session, null);
      expect(tester.getRect(bar), place);
    });
  });

  testWidgets('a playing book keeps its bar until it is paused', (
    tester,
  ) async {
    await evening(tester, (evening) async {
      final tour = evening.tour;
      await keepListening(tour);
      final session = tour.session;
      await says(tour, session, tour.book.id);
      expect(bar, findsNothing);
      await says(tour, session, null);
      await tour.tap('Play');
      await says(tour, session, tour.book.id);
      expect(bar, findsOneWidget);
      await photograph(tour, 'bar-playing');
      await tour.tap('Pause');
      await tour.settle(24);
      expect(bar, findsNothing);
      await says(tour, session, null);
      expect(bar, findsOneWidget);
    });
  });
}
