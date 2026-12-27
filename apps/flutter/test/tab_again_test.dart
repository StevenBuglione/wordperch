import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/details.dart';
import 'package:wordperch_playground/reader/front/library_page.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final window in const [Size(402, 874), Size(1194, 834)]) {
    group('at $window', () {
      var place = 0.0;

      List<String> said(WidgetTester tester) => [
        for (final one in tester.takeAnnouncements()) one.message,
      ];

      ScrollPosition library(WidgetTester tester) => tester
          .stateList<ScrollableState>(
            find.descendant(
              of: find.byType(FrontLibrary, skipOffstage: false),
              matching: find.byType(Scrollable, skipOffstage: false),
            ),
          )
          .map((state) => state.position)
          .firstWhere((position) => position.axis == Axis.vertical);

      Future<void> tab(PhoneTour tour, String name) async {
        await tour.tester.tap(find.bySemanticsLabel(name).hitTestable().last);
        await tour.settle(60);
      }

      Future<void> run(
        WidgetTester tester,
        Future<void> Function(PhoneTour tour) body,
      ) => PhoneTour.run(tester, screen: window, (tour) async {
        await tab(tour, 'Library');
        said(tester);
        final at = library(tester);
        at.jumpTo(at.maxScrollExtent.clamp(0, 240));
        await tour.settle(20);
        place = at.pixels;
        expect(place, greaterThan(60));
        await body(tour);
      });

      testWidgets('the open tab goes to its top and says so', (tester) async {
        await run(tester, (tour) async {
          await tab(tour, 'Library');
          expect(library(tester).pixels, 0);
          expect(said(tester), ['Library, top']);
          await tab(tour, 'Library');
          expect(said(tester), ['Library, top']);
        });
      });

      testWidgets('a page above the tab closes first, and the place stays', (
        tester,
      ) async {
        await run(tester, (tour) async {
          await tour.visit(['book', tour.book.id]);
          expect(find.byType(BookDetails), findsOneWidget);
          await tab(tour, 'Library');
          expect(find.byType(BookDetails), findsNothing);
          expect(library(tester).pixels, place);
          expect(said(tester), ['Library']);
        });
      });

      testWidgets('another tab and back keeps the place', (tester) async {
        await run(tester, (tour) async {
          await tab(tour, 'Home');
          await tab(tour, 'Library');
          expect(library(tester).pixels, place);
          expect(said(tester), isEmpty);
        });
      });
    });
  }
}
