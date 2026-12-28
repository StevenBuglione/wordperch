import 'dart:convert';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/domain/text_anchor.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/notebook/page/view.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/studio/sample_pages.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  test('words that begin with a mark get no second one', () {
    const english = ReaderStrings('en'), spanish = ReaderStrings('es');
    expect(english.quotedOnce('Mara laughed.'), '“Mara laughed.”');
    expect(english.quotedOnce('“I do,” said Jory.'), '“I do,” said Jory.');
    expect(spanish.quotedOnce('Mara se rio.'), '«Mara se rio.»');
    expect(spanish.quotedOnce('«Sí», dijo Jory.'), '«Sí», dijo Jory.');
  });

  test('a day in the middle of a Spanish sentence begins small', () {
    const english = ReaderStrings('en'), spanish = ReaderStrings('es');
    expect(spanish.midway('Hoy, 19:21'), 'hoy, 19:21');
    expect(spanish.midway('27 dic, 4:00'), '27 dic, 4:00');
    expect(spanish.midway(''), '');
    expect(english.midway('Today, 19:21'), 'Today, 19:21');
  });

  for (final (name, screen) in [
    ('a phone', const Size(402, 874)),
    ('an iPad', const Size(1194, 834)),
    ('an iPad upright', const Size(834, 1194)),
    ('a wide window', const Size(1440, 900)),
  ]) {
    testWidgets('a quotation in a page opens at its own place on $name', (
      tester,
    ) async {
      await PhoneTour.run(tester, screen: screen, (tour) async {
        final (place, cited) = await _follow(tour);
        expect(place, greaterThan(0));
        expect(cited?.start, place);
        expect(find.text(_changed), findsNothing);
      });
    });
  }

  testWidgets('a passage that did change still says so', (tester) async {
    await PhoneTour.run(
      tester,
      screen: const Size(402, 874),
      replies: {'GET me/notebook/pages/trust': _withOtherWords},
      (tour) async {
        final (_, cited) = await _follow(tour);
        expect(cited, isNull);
        expect(find.text(_changed), findsOneWidget);
      },
    );
  });
}

final _changed = const ReaderStrings('en').tvReaderCitationChanged;

Future<(int, ReadRange?)> _follow(PhoneTour tour) async {
  await tour.visit(['notebook']);
  await tour.tap('Why Mara trusts the map');
  await tour.tester.tap(
    find
        .descendant(
          of: find.byType(NotePageView),
          matching: find.bySemanticsLabel('Chapter 1. Open in the book'),
        )
        .first,
  );
  await tour.settle(20);
  final page = tour.tester.widget<ReadingPage>(find.byType(ReadingPage));
  final body = tour.tester.widget<PageBody>(find.byType(PageBody));
  return (
    int.parse(page.citation!.anchor.split('#').last),
    body.reader.citedRange,
  );
}

http.Response _withOtherWords() {
  final page = SamplePages.latest!.reply(
    'GET',
    'me/notebook/pages/trust',
    {},
    {},
    [],
  )!;
  final told = jsonDecode(jsonEncode(page.body)) as Map<String, Object?>;
  for (final block in (told['blocks']! as List).cast<Map<String, Object?>>()) {
    if (block['kind'] == 'passage') block['text'] = 'Words of an older book.';
  }
  return http.Response(
    jsonEncode(told),
    200,
    headers: {'content-type': 'application/json; charset=utf-8'},
  );
}
