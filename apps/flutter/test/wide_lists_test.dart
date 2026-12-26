import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/cover_grid.dart';
import 'package:wordperch_playground/reader/wide/column.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final window in const [
    Size(620, 900),
    Size(834, 1194),
    Size(1194, 834),
    Size(1440, 900),
    Size(1920, 1080),
  ]) {
    testWidgets('a list of books keeps the margins at $window', (tester) async {
      final server = FrontServer([
        for (var id = 1; id < 9; id++) FrontServer.book(id),
      ]);
      await PhoneTour.run(tester, screen: window, replies: {'*': server.call}, (
        tour,
      ) async {
        await tour.visit(['library']);
        await tour.settle(20);
        await tour.tap('Unread');
        await tour.settle();
        final tiles = find.descendant(
          of: find.byType(CoverGrid),
          matching: find.byType(BookCover),
        );
        expect(tiles, findsWidgets);
        final inside = tester.element(tiles.first);
        final side = WideColumn.side(inside);
        final page = tester.getRect(find.byType(CustomScrollView).last);
        for (final tile in tiles.evaluate()) {
          final cover = tester.getRect(find.byWidget(tile.widget));
          expect(cover.left, greaterThanOrEqualTo(page.left + side - .1));
          expect(cover.right, lessThanOrEqualTo(page.right - side + .1));
          expect(cover.width, lessThan(200));
        }
      });
    });
  }
}
