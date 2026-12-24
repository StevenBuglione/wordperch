import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/note_facts.dart';
import 'package:wordperch_playground/domain/note_markup.dart';
import 'package:wordperch_playground/domain/study_entry.dart';
import 'package:wordperch_playground/reader/answers/prose.dart';
import 'package:wordperch_playground/reader/notes/detail.dart';
import 'package:wordperch_playground/ui/editor/manuscript.dart';

import 'support/phone_tour.dart';

const _answer = '''
**The ink.** Mara mixes it from *oak galls* and rust.

- Oak galls
- Rust

> The ink was still wet.

| Who | What |
| --- | --- |
| Mara | The ink |
| Jory | The bell |''';

NoteFacts _note(String body, {String kind = 'note', String? quote}) =>
    NoteFacts({
      'id': 'n',
      'kind': kind,
      'title': 'Chapter 1',
      'bookTitle': 'The Lantern',
      'chapter': 'Chapter 1',
      'body': body,
      'quote': quote,
    });

Future<void> _shown(
  WidgetTester tester,
  NoteFacts note,
  Future<void> Function() then,
) => PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
  await tour.show(
    NoteContent(
      note,
      NoteCatalog([note.note]),
      read: null,
      ask: null,
      tag: (_) {},
      related: (_) {},
      split: false,
    ),
  );
  await tour.settle();
  await then();
});

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('a saved answer looks as it did in the chat', (tester) async {
    await _shown(tester, _note(_answer), () async {
      expect(find.byType(AnswerProse), findsOneWidget);
      expect(find.byType(Table), findsOneWidget);
      expect(find.textContaining('**', findRichText: true), findsNothing);
      expect(find.textContaining('|', findRichText: true), findsNothing);
      expect(
        find.textContaining('oak galls', findRichText: true),
        findsWidgets,
      );
    });
  });

  testWidgets('a note typed by hand looks as it did before', (tester) async {
    const typed = 'Jory lied\n\n5 * 3 * 2 stones, #1 is Mara\'s.\n    See p. 4';
    await _shown(tester, _note(typed), () async {
      expect(find.byType(AnswerProse), findsNothing);
      expect(find.text('Jory lied'), findsOneWidget);
    });
  });

  test('only words with formatting are read as formatted', () {
    for (final words in [
      _answer,
      '# The ink\nMara mixes it.',
      '```\ncode\n```',
      '1. Mara\n2. Jory',
      '• Mara\n• Jory',
      'See [the map](https://example.org).',
    ]) {
      expect(carriesMarkup(words), isTrue, reason: words);
    }
    for (final words in [
      '',
      'Jory lied.',
      'Jory lied.\nMara knew.\n\n---\n\nWhy?',
      '    indented by hand',
      '5 * 3 * 2',
      'snake_case_name and #tag',
      'https://example.org',
    ]) {
      expect(carriesMarkup(words), isFalse, reason: words);
    }
  });

  test('previews say the words without the marks', () {
    const plain =
        'The ink. Mara mixes it from oak galls and rust.\nOak galls\nRust\n'
        'The ink was still wet.\nWho, What\nMara, The ink\nJory, The bell';
    expect(notePiece(_answer), plain);
    expect(_note(_answer).brief, plain);
    expect(_note(_answer).name, startsWith('The ink. Mara mixes it'));
    expect(notePiece('5 * 3 * 2 stones'), '5 * 3 * 2 stones');
  });

  test("a highlight keeps the book's own words", () {
    const quote = '1. *The Harbour*';
    expect(_note('', kind: 'highlight', quote: quote).brief, quote);
  });

  testWidgets('opening a formatted note to edit changes nothing in it', (
    tester,
  ) async {
    final field = TextEditingController(text: _answer);
    final manuscript = Manuscript(field);
    await tester.pump();
    expect(field.text, _answer);
    expect(StudyEntry.parse(_answer).changedFrom(field.text), isFalse);
    manuscript.dispose();
    field.dispose();
  });
}
