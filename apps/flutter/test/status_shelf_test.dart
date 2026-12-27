import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/cover_grid.dart';
import 'package:wordperch_playground/reader/front/library_page.dart';
import 'package:wordperch_playground/reader/wide/library.dart';
import 'package:wordperch_playground/reader/wide/tabs.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

const _windows = [
  Size(768, 1024),
  Size(834, 1194),
  Size(1024, 768),
  Size(1194, 834),
  Size(1440, 900),
];
const _long = 'Unread from authors you finish';

void main() {
  setUpAll(PhoneTour.loadFonts);

  final server = FrontServer([
    for (var id = 1; id < 40; id++) FrontServer.book(id),
  ]);

  Future<void> library(
    WidgetTester tester,
    Size window,
    double textScale,
    Future<void> Function(PhoneTour tour) body,
  ) => PhoneTour.run(
    tester,
    screen: window,
    textScale: textScale,
    replies: {'*': server.call},
    (tour) async {
      await tour.visit(['library']);
      await tour.settle(20);
      await body(tour);
    },
  );

  void clear(WidgetTester tester, Finder name) {
    final tabs = tester.getRect(find.byType(WideTabs).last);
    final words = tester.getRect(name);
    expect(words.overlaps(tabs), isFalse, reason: '$words is under $tabs');
    final line = tester.renderObject<RenderParagraph>(
      find.descendant(of: name, matching: find.byType(RichText)),
    );
    expect(line.didExceedMaxLines, isFalse);
  }

  for (final window in _windows) {
    for (final textScale in const [1.0, 1.35, 1.9]) {
      testWidgets(
        'a shelf’s name stands clear of the tabs at $window, text $textScale',
        (tester) => library(tester, window, textScale, (tour) async {
          await tour.tap('Unread');
          await tour.settle(20);
          final wide = find.byType(WideLibrary);
          clear(
            tester,
            wide.evaluate().isEmpty
                ? find.text('Unread').last
                : find.descendant(of: wide, matching: find.text('Library')),
          );
        }),
      );

      testWidgets(
        'a long name is whole and rides away at $window, text $textScale',
        (tester) => library(tester, window, textScale, (tour) async {
          final front = find.byType(FrontLibrary);
          final shelf = tester.widget<FrontLibrary>(front);
          showBookGrid(
            tester.element(front),
            (_) => _long,
            CoverGrid(
              shelf.session,
              [
                for (var id = 1; id < 30; id++)
                  CatalogBook.fromJson(FrontServer.book(id)),
              ],
              shelf.open,
              framed: true,
            ),
          ).ignore();
          await tour.settle(30);
          final name = find.text(_long).last;
          clear(tester, name);
          final tabs = tester.getRect(find.byType(WideTabs).last);
          final beside = tester.getCenter(name).dy < tabs.bottom;
          final covers = tester.getRect(
            find
                .descendant(
                  of: find.byType(CoverGrid),
                  matching: find.byType(BookCover),
                )
                .first,
          );
          expect(tester.getRect(name).bottom, lessThan(covers.top + 1));
          await tester.dragFrom(
            Offset(window.width / 2, window.height * .7),
            const Offset(0, -300),
          );
          await tour.settle(20);
          if (beside) clear(tester, name);
        }),
      );
    }
  }
}
