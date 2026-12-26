import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/quotation.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  test('words that begin with a mark get no second one', () {
    expect(inQuotes('Mara laughed.'), '“Mara laughed.”');
    expect(inQuotes('“I do,” said Jory.'), '“I do,” said Jory.');
  });

  testWidgets('a quotation in a page of the Notebook opens at its own place', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      await tour.visit(['notebook']);
      await tour.tap('Why Mara trusts the map');
      await tour.tap('Chapter 1');
      await tour.settle(30);
      final page = tester.widget<ReadingPage>(find.byType(ReadingPage));
      final place = int.parse(page.citation!.anchor.split('#').last);
      expect(place, greaterThan(0));
      expect(
        tester.widget<PageBody>(find.byType(PageBody)).reader.citedRange!.start,
        place,
      );
      expect(
        find.text(const ReaderStrings('en').tvReaderCitationChanged),
        findsNothing,
      );
    });
  });
}
