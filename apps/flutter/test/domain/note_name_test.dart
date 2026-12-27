import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/note_facts.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/notes/placed.dart';

const _english = ReaderStrings('en'), _spanish = ReaderStrings('es');

NoteFacts _note(
  String kind, {
  String title = 'Chapter 1',
  String chapter = 'Chapter 1',
  String body = '',
  String? quote,
}) => NoteFacts({
  'id': 'n',
  'kind': kind,
  'title': title,
  'bookTitle': 'The Lantern',
  'chapter': chapter,
  'body': body,
  'quote': quote,
});

void main() {
  test('a note the server names after its chapter goes by its own words', () {
    final notes = [
      _note('note', body: 'Jory promised to keep the lantern lit.\n\n#recap'),
      _note('note', body: 'Mara hid the key.'),
      _note('highlight', quote: 'The harbour went dark.'),
    ];
    expect(notes.map((n) => n.name), [
      'Jory promised to keep the lantern lit.',
      'Mara hid the key.',
      'The harbour went dark.',
    ]);
    expect(notes.map((n) => n.shelfIn(_english)).toSet(), {
      'Chapter 1  ·  The Lantern',
    });
    expect(notes.map((n) => n.shelfIn(_spanish)).toSet(), {
      'Capítulo 1  ·  The Lantern',
    });
  });

  test('a highlight without a chapter is not called Highlight', () {
    final note = _note(
      'highlight',
      title: 'Highlight',
      chapter: 'OEBPS/one.xhtml',
      quote: 'The harbour went dark.',
    );
    expect(note.name, 'The harbour went dark.');
    expect(note.shelfIn(_english), 'The Lantern');
  });

  test('a saved study note keeps the title it has', () {
    final note = _note(
      'study',
      title: 'Who lit the lamp',
      chapter: 'one',
      body: '# Who lit the lamp\nMara did.',
    );
    expect(note.name, 'Who lit the lamp');
    expect(note.shelfIn(_english), 'The Lantern');
  });

  test('a note of several lines is named by the first', () {
    const body = 'The missing bridge\nA map can be out of date.';
    expect(_note('note', body: body).name, 'The missing bridge');
  });

  test('a long note is named by its first words', () {
    final spaced = _note('note', body: 'lantern ' * 60).name;
    expect(spaced.length, lessThanOrEqualTo(141));
    expect(spaced, endsWith('lantern…'));
    expect(_note('note', body: '灯' * 400).name, '${'灯' * 140}…');
  });

  test(
    'only the words the server makes up are put in the reader\'s language',
    () {
      expect(placeLabel(_spanish, 'Chapter 12'), 'Capítulo 12');
      expect(placeLabel(_english, 'Chapter 12'), 'Chapter 12');
      expect(
        placeLabel(_spanish, 'Chapter 12: The Tide'),
        'Chapter 12: The Tide',
      );
      expect(placeLabel(_spanish, 'The Tide'), 'The Tide');
      expect(notePlace(_spanish, const {'chapter': 'text/one.xhtml'}), '');
    },
  );
}
