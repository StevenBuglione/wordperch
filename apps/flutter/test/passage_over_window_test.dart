import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/note_review.dart';
import 'package:wordperch_playground/reader/notes/practice.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final window in const [
    Size(402, 874),
    Size(834, 1194),
    Size(1194, 834),
    Size(1440, 900),
  ]) {
    testWidgets('A cited passage opens over the whole window at $window', (
      tester,
    ) async {
      final heard = tester.ensureSemantics();
      await PhoneTour.run(tester, (tour) async {
        await tour.visit(['notebook']);
        await tour.tap('All highlights and notes');
        await tour.tap('The missing bridge');
        await tour.tap('Explain');
        await tour.tap('Read passage');
        expect(tester.getSize(find.byType(ReadingPage)), window);
        await tour.tap('Close book');
        expect(find.byType(ReadingPage), findsNothing);
        expect(find.text('Read passage'), findsOneWidget);
      }, screen: window);
      heard.dispose();
    });
  }

  for (final (row, page) in [
    ('Review cards', CardRound),
    ('Practice all', PracticeNotes),
  ]) {
    testWidgets('$row from the list of notes covers the whole window', (
      tester,
    ) async {
      const window = Size(1194, 834);
      final heard = tester.ensureSemantics();
      await PhoneTour.run(tester, (tour) async {
        await tour.visit(['notebook']);
        await tour.tap('All highlights and notes');
        await tour.tap('Notebook tools');
        await tour.tap(row);
        expect(tester.getSize(find.byType(page)), window);
      }, screen: window);
      heard.dispose();
    });
  }
}
