import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/location.dart';
import 'package:wordperch_playground/reader/details.dart';
import 'package:wordperch_playground/reader/front/group_page.dart';
import 'package:wordperch_playground/reader/front/library_page.dart';

import 'support/phone_tour.dart';
import 'support/sample_browser.dart';

const _harbour = ['shelf', 'series', '12', 'The Harbour novels'];

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final window in const [
    Size(402, 874),
    Size(874, 402),
    Size(834, 1194),
    Size(1194, 834),
    Size(1440, 900),
  ]) {
    group('at $window', () {
      late SampleBrowser web;

      ScrollPosition down(WidgetTester tester, Type page) => tester
          .stateList<ScrollableState>(
            find.descendant(
              of: find.byType(page),
              matching: find.byType(Scrollable),
            ),
          )
          .map((state) => state.position)
          .firstWhere(
            (position) =>
                position.axis == Axis.vertical && position.maxScrollExtent > 40,
          );

      Future<void> tab(PhoneTour tour, String name) async {
        await tour.tester.tap(find.bySemanticsLabel(name).hitTestable().last);
        await tour.settle(60);
      }

      Future<void> run(
        WidgetTester tester,
        Future<void> Function(PhoneTour tour) body,
      ) {
        web = SampleBrowser();
        return PhoneTour.run(tester, screen: window, history: web, (
          tour,
        ) async {
          await tab(tour, 'Library');
          await tour.visit(_harbour);
          await tour.settle(40);
          await body(tour);
        });
      }

      Future<double> deeper(PhoneTour tour) async {
        await tour.visit(['book', tour.book.id]);
        await tour.settle(40);
        final at = down(tour.tester, BookDetails);
        at.jumpTo(at.maxScrollExtent.clamp(0, 160));
        await tour.settle(20);
        expect(at.pixels, greaterThan(20));
        return at.pixels;
      }

      testWidgets('another tab and back finds the open page', (tester) async {
        await run(tester, (tour) async {
          final page = tester.state(
            find.byType(BookDetails).evaluate().isEmpty
                ? find.byType(FrontLibrary, skipOffstage: false)
                : find.byType(BookDetails),
          );
          expect(page.mounted, isTrue);
          final place = await deeper(tour);
          final book = tester.state(find.byType(BookDetails));
          await tab(tour, 'Home');
          expect(find.byType(BookDetails), findsNothing);
          expect(web.place, ReaderLocation.home);
          await tab(tour, 'Library');
          expect(tester.state(find.byType(BookDetails)), same(book));
          expect(down(tester, BookDetails).pixels, place);
          expect(web.place.key, 'book');
          web.go(-1);
          await tour.settle(60);
          expect(find.byType(BookDetails), findsNothing);
          expect(web.place.key, 'shelf');
          web.go(-1);
          await tour.settle(60);
          expect(web.place.key, 'library');
          expect(find.byType(FrontLibrary), findsOneWidget);
          web.go(-1);
          await tour.settle(60);
          expect(web.place, ReaderLocation.home);
        });
      });

      testWidgets('the open tab closes all its pages at once', (tester) async {
        await run(tester, (tour) async {
          await deeper(tour);
          await tester.tap(find.bySemanticsLabel('Library').hitTestable().last);
          await tester.pump();
          await tester.pump(const Duration(milliseconds: 60));
          expect(find.byType(BookDetails), findsOneWidget);
          expect(find.byType(FrontGroup), findsNothing);
          await tour.settle(60);
          expect(find.byType(BookDetails), findsNothing);
          expect(find.byType(FrontLibrary), findsOneWidget);
          expect(web.place.key, 'library');
          await tab(tour, 'Home');
          await tab(tour, 'Library');
          expect(find.byType(BookDetails), findsNothing);
        });
      });

      testWidgets('each tab keeps pages of its own', (tester) async {
        await run(tester, (tour) async {
          await tab(tour, 'Home');
          await deeper(tour);
          await tab(tour, 'Library');
          expect(find.byType(BookDetails), findsNothing);
          expect(web.place.key, 'shelf');
          await tab(tour, 'Home');
          expect(find.byType(BookDetails), findsOneWidget);
          await tab(tour, 'Home');
          await tab(tour, 'Library');
          expect(web.place.key, 'shelf');
        });
      });

      testWidgets('a link or Back finds the tab at its root', (tester) async {
        await run(tester, (tour) async {
          await tab(tour, 'Home');
          await tour.visit(['library']);
          await tour.settle(60);
          expect(web.place.key, 'library');
          expect(find.byType(FrontLibrary), findsOneWidget);
          await tab(tour, 'Home');
          await deeper(tour);
          await tab(tour, 'Library');
          web.go(-1);
          await tour.settle(60);
          expect(web.place, ReaderLocation.home);
          expect(find.byType(BookDetails), findsNothing);
          expect(tester.takeException(), isNull);
        });
      });
    });
  }
}
