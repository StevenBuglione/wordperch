import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/notebook.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('leaving Highlights stays with the older notes', (tester) async {
    await PhoneTour.run(tester, screen: const Size(422, 884), (tour) async {
      await tour.visit(['highlights']);
      await tour.tap('Notes');
      await tour.settle(20);
      expect(find.byType(NotebookPage).hitTestable(), findsOneWidget);
    });
  });
}
