import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';

import '../tool/spoken.dart';

void main() {
  Future<void> open(WidgetTester t, String language) => t.pumpWidget(
    MaterialApp(
      locale: Locale(language),
      supportedLocales: readerLocales,
      localizationsDelegates: const [
        ReaderStringsDelegate(),
        ...GlobalMaterialLocalizations.delegates,
      ],
      home: const SizedBox(),
    ),
  );

  testWidgets('a problem is told in the language the app shows', (t) async {
    const lost = ApiFailure(503, 'server_unavailable');
    await open(t, 'es');
    expect(humanError(lost), const ReaderStrings('es').problemUnreachable);
    await open(t, 'en');
    expect(humanError(lost), const ReaderStrings('en').problemUnreachable);
  });

  testWidgets('a paused loan says only that the book is away', (t) async {
    const paused = ApiFailure(503, 'loan_paused');
    for (final language in ['es', 'en']) {
      await open(t, language);
      expect(humanError(paused), ReaderStrings(language).problemLoanPaused);
    }
  });

  List<String> said(String code) => [for (final w in wordsIn(code)) w.text];

  test('words written into a page are noticed', () {
    expect(said("Text('Nothing here yet')"), ['Nothing here yet']);
    expect(said(r"Text('$count books')"), ['{} books']);
    expect(said("Text('Books')"), ['Books']);
    expect(said("{ final a = b ? 'No books' : 'All books'; }"), [
      'No books',
      'All books',
    ]);
    expect(said("{'No books': 1}"), isEmpty);
    expect(said(r"Text('$n ${n == 1 ? 'book' : 'books'}')"), ['books']);
    expect(said("Text(\n  'Two parts '\n  'of one text',\n)"), [
      'Two parts of one text',
    ]);
    expect(said('Text(context.words.commonCancel)'), isEmpty);
  });

  test('words no reader sees are left alone', () {
    expect(said("const Key('Open book')"), isEmpty);
    expect(said("throw StateError('No book is open')"), isEmpty);
    expect(said("session.get('/api/books')"), isEmpty);
    expect(said("switch (kind) { 'book' => 1, _ => 0 }"), isEmpty);
    expect(said("import 'package:flutter/widgets.dart';"), isEmpty);
  });

  Rules list(String words, String places, String left) =>
      rules('{"words": $words, "places": $places, "left": $left}');
  const page = {'lib/a.dart': "Text('Kavita'); Text('Read it');"};

  test('an exception needs its exact text and a reason', () {
    final named = list('{"Kavita": "a product name"}', '{}', '{}');
    expect(
      [for (final w in english(page, named)['lib/a.dart']!) w.text],
      ['Read it'],
    );
    expect(stale(page, named), isEmpty);
    expect(stale(page, list('{"Kavita": ""}', '{}', '{}')), hasLength(1));
    expect(stale(page, list('{"Plex": "a name"}', '{}', '{}')), hasLength(1));
    final placed = list('{}', '{"lib/b.dart": {"Kavita": "a name"}}', '{}');
    expect(english(page, placed)['lib/a.dart'], hasLength(2));
    expect(stale(page, placed), hasLength(1));
  });

  test('the count of texts still to move only goes down', () {
    final found = english(page, list('{}', '{}', '{}'));
    expect(weigh(found, {'lib/a.dart': 2}), isEmpty);
    expect(weigh(found, {'lib/a.dart': 1}), hasLength(2));
    expect(weigh(found, {'lib/a.dart': 3}), hasLength(1));
    expect(weigh({}, {'lib/a.dart': 1}), hasLength(1));
  });
}
