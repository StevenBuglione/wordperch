import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/details.dart';

import 'support/phone_tour.dart';

void main() {
  testWidgets('a closed book page no longer follows the library', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      final session = tour.session;
      final book = await session.catalog.book('test');
      await tour.show(
        BookDetails(session, book, (_) {}, (_, _, [_]) {}, listen: (_) {}),
      );
      await tour.settle(24);
      expect(find.byType(BookDetails), findsOneWidget);
      Navigator.of(tester.element(find.byType(BookDetails))).pop();
      await tour.settle(24);
      expect(find.byType(BookDetails, skipOffstage: false), findsNothing);
      session.refresh();
      await tour.settle(24);
      expect(tester.takeException(), isNull);
    });
  });
}
