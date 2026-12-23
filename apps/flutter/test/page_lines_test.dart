import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/chapter_surface.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final scale in const [1.0, 2.0]) {
    testWidgets('No line of a page is cut at text size $scale', (tester) async {
      await PhoneTour.run(
        tester,
        (tour) async {
          final book = await tour.session.catalog.book('test');
          await tour.show(ReadingPage(tour.session, book, null));
          await tour.settle(40);
          expect(find.byType(ReadingPage), findsOneWidget);
          final blocks = find.descendant(
            of: find.byType(ChapterSurface),
            matching: find.byElementPredicate(
              (element) => element.renderObject is RenderEditable,
            ),
          );
          expect(blocks, findsWidgets);
          for (final block in blocks.evaluate()) {
            final drawn = block.renderObject! as RenderEditable;
            expect(
              drawn.getMaxIntrinsicHeight(drawn.size.width),
              lessThanOrEqualTo(drawn.size.height + .5),
              reason: drawn.plainText,
            );
          }
        },
        screen: const Size(402, 874),
        textScale: scale,
      );
    });
  }
}
