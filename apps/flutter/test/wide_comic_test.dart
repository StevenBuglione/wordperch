import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/print_image.dart';
import 'package:wordperch_playground/reader/print_spread.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/phone_tour.dart';

Finder paper(int page) => find
    .descendant(
      of: find.byWidgetPredicate((w) => w is PrintImage && w.index == page),
      matching: find.byType(SizedBox),
    )
    .first;

const _pictures = String.fromEnvironment('PICTURES');

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> comic(
    WidgetTester tester,
    Size screen,
    Future<void> Function(PhoneTour tour) body,
  ) => PhoneTour.run(
    tester,
    (tour) async {
      await tour.show(ReadingPage(tour.session, tour.book, null));
      await tour.settle(40);
      await body(tour);
    },
    screen: screen,
    layout: 'comic',
  );

  double left(WidgetTester t, int page) => t.getRect(paper(page)).left;
  double right(WidgetTester t, int page) => t.getRect(paper(page)).right;

  List<int> open(WidgetTester t) =>
      t.widget<PrintSpread>(find.byType(PrintSpread)).pages;

  Future<void> turn(WidgetTester t, PhoneTour tour) async {
    t.widget<PrintSpread>(find.byType(PrintSpread)).turn(1);
    await tour.settle(40);
  }

  Future<void> picture(PhoneTour tour, String name) async {
    if (_pictures.isNotEmpty) await tour.photograph('$_pictures/$name.png');
  }

  for (final (screen, pages) in const [
    (Size(1194, 834), [1, 2]),
    (Size(1440, 900), [1, 2]),
    (Size(834, 1194), [1]),
  ]) {
    testWidgets('A comic opens ${pages.length} at a time at $screen', (
      t,
    ) async {
      await comic(t, screen, (tour) async {
        expect(open(t), [0]);
        await picture(tour, 'cover-${screen.width}');
        await turn(t, tour);
        expect(open(t), pages);
        await picture(tour, 'open-${screen.width}');
        if (pages.length == 2) expect(right(t, 1), closeTo(left(t, 2), .5));
      });
    });
  }

  testWidgets('An upright window offers two pages', (t) async {
    await comic(t, const Size(834, 1194), (tour) async {
      await tour.tap('Display');
      await tour.settle(20);
      await picture(tour, 'menu');
      await t.tap(find.text('Two pages'));
      await tour.settle(30);
      await turn(t, tour);
      expect(open(t), [1, 2]);
      await picture(tour, 'chosen');
    });
  });
}
