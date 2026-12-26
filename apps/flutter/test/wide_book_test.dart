import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/wide/book.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (window, scale) in const [
    (Size(834, 1194), 1.0),
    (Size(1194, 834), 1.0),
    (Size(1194, 834), 1.9),
    (Size(1440, 900), 1.0),
  ]) {
    testWidgets(
      'a borrowed book says from whom and until when at $window, $scale',
      (tester) =>
          PhoneTour.run(tester, screen: window, textScale: scale, (tour) async {
            final line = find.descendant(
              of: find.byType(WideBook),
              matching: find.textContaining('Borrowed from Robin until '),
            );
            await tour.visit(['book', tour.book.id]);
            await tour.settle(20);
            expect(find.byType(WideBook), findsOneWidget);
            expect(line, findsNothing);
            await tour.visit(['home']);
            await tour.settle(20);
            tour.library.books.first['loan'] = {
              'id': 'loan',
              'lender': 'Robin',
              'dueAt': 1798675200,
              'canRenew': true,
            };
            await tour.visit(['book', tour.book.id]);
            await tour.settle(20);
            expect(line, findsOneWidget);
          }),
    );
  }
}
