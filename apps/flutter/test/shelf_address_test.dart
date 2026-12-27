import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/front/library_page.dart';
import 'package:wordperch_playground/reader/library_grid.dart';
import 'package:wordperch_playground/reader/library_shelf_page.dart';

import 'support/phone_tour.dart';
import 'support/sample_browser.dart';

String? _shelf() => find
    .byType(LibraryGrid)
    .evaluate()
    .map((e) => (e.widget as LibraryGrid).only)
    .singleOrNull;

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final screen in const [Size(402, 874), Size(1440, 900)]) {
    for (final shelf in libraryShelves) {
      testWidgets('$shelf opens from its address at $screen', (tester) async {
        final browser = SampleBrowser();
        await PhoneTour.run(
          tester,
          screen: screen,
          browser: true,
          history: browser,
          path: ['library', shelf],
          (tour) async {
            await tour.settle(20);
            expect(_shelf(), shelf);
            expect(browser.place.parts, ['library', shelf]);
            browser.go(-1);
            await tour.settle(20);
            expect(_shelf(), isNull);
            expect(find.byType(FrontLibrary), findsOne);
            expect(browser.place.parts, ['library']);
          },
        );
      });
    }

    testWidgets('a shelf opens after the welcome page at $screen', (
      tester,
    ) async {
      await PhoneTour.run(
        tester,
        screen: screen,
        welcomed: false,
        browser: true,
        history: SampleBrowser(),
        path: const ['library', 'reading'],
        (tour) async {
          await tour.tap('Start reading');
          await tour.settle(20);
          expect(_shelf(), 'reading');
          expect(find.text('Try again'), findsNothing);
        },
      );
    });

    testWidgets('an unknown shelf opens Library at $screen', (tester) async {
      await PhoneTour.run(
        tester,
        screen: screen,
        browser: true,
        history: SampleBrowser(),
        path: const ['library', 'elsewhere'],
        (tour) async {
          await tour.settle(20);
          expect(_shelf(), isNull);
          expect(find.byType(FrontLibrary), findsOne);
        },
      );
    });
  }
}
