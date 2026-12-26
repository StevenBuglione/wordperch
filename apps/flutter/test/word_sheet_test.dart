import 'dart:convert';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/word_lookup.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/phone_tour.dart';

const Json _defined = {
  'word': 'tide',
  'definition': 'The rise and fall of the sea.',
  'partOfSpeech': 'noun',
  'definedBy': 'dictionary',
  'upTo': 1,
  'count': 0,
  'moments': <Json>[],
};

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final language in ['en', 'es']) {
    testWidgets('a saved word is kept with its passage and said in $language', (
      tester,
    ) async {
      final saved = <Json>[];
      http.Response? keep(http.BaseRequest request) {
        saved.add(jsonDecode((request as http.Request).body) as Json);
        return null;
      }

      await PhoneTour.run(
        tester,
        screen: const Size(402, 874),
        settings: const {'reader.layout': 'scroll'},
        replies: {
          'POST books/test/word': _defined,
          'POST books/test/notes': keep,
          'GET me/preferences': {
            'values': {'ui.language': language},
          },
        },
        (tour) async {
          final book = await tour.session.catalog.book('test');
          await tour.show(ReadingPage(tour.session, book, null));
          await tour.settle(40);
          final page = tester.widget<PageBody>(find.byType(PageBody).first);
          final r = page.reader;
          final at = r.text.indexOf('tide');
          final word = PickedWord.from(r.text, (start: at, end: at + 4))!;
          page.lookup!(word);
          await tour.settle(20);
          final words = ReaderStrings(language);
          expect(find.text('The rise and fall of the sea.'), findsOneWidget);
          await tour.tap(words.readerWordSave);
          expect(
            saved.single['body'],
            '(noun) The rise and fall of the sea. #word',
          );
          expect(find.text(words.readerWordSaved('tide')), findsOneWidget);
        },
      );
    });
  }
}
