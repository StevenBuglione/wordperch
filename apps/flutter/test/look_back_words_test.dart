import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart' show Json;
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/looking_back/heading.dart';

Json _moment(String kind, List<String> names, {String? written}) => {
  'kind': kind,
  'title': 'what the server said',
  'names': names,
  'written': ?written,
};

void main() {
  for (final (language, said) in [
    (
      'en',
      [
        'First time we meet Mr. Denny',
        'Ada',
        'Ada and Ben',
        'Ada, Ben and Isabel',
        'You highlighted this',
        'You wrote “so sad”',
        'what the server said',
      ],
    ),
    (
      'es',
      [
        'Primera vez que aparece Mr. Denny',
        'Ada',
        'Ada y Ben',
        'Ada, Ben e Isabel',
        'Subrayaste esto',
        'Escribiste “so sad”',
        'what the server said',
      ],
    ),
  ]) {
    testWidgets('A heading is said in the app’s language, $language', (
      tester,
    ) async {
      late ReaderStrings words;
      await tester.pumpWidget(
        Localizations(
          locale: Locale(language),
          delegates: const [
            ReaderStringsDelegate(),
            DefaultWidgetsLocalizations.delegate,
          ],
          child: Builder(
            builder: (context) {
              words = context.words;
              return const SizedBox();
            },
          ),
        ),
      );
      expect([
        for (final moment in [
          _moment('first', ['Mr. Denny']),
          _moment('together', ['Ada']),
          _moment('together', ['Ada', 'Ben']),
          _moment('together', ['Ada', 'Ben', 'Isabel']),
          _moment('note', [], written: ''),
          _moment('note', [], written: 'so sad'),
          _moment('note', []),
        ])
          headingOf(words, moment),
      ], said);
    });
  }
}
