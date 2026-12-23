import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/notes.dart';
import 'package:wordperch_playground/domain/note_facts.dart';
import 'package:wordperch_playground/domain/paragraphs.dart';
import 'package:wordperch_playground/domain/study_shortcuts.dart';
import 'package:wordperch_playground/reader/chapter_style.dart';

Map<String, dynamic> note(String? placement) => {
  'id': 'n',
  'bookId': 'harbor',
  'bookTitle': 'The Harbor',
  'kind': 'note',
  'chapter': 'Chapter 2',
  'href': 'a#4',
  'quote': 'ferry',
  'body': 'It left at dawn.\n\n#recap',
  'revision': 1,
  'placement': ?placement,
};

void main() {
  test('a note in another edition says so and claims no passage here', () {
    for (final placement in ['review', 'left']) {
      final facts = NoteFacts(note(placement));
      expect(facts.elsewhere, isTrue);
      expect(facts.location, isEmpty);
      expect(facts.passage, isNull);
      expect(savedTarget(facts.note), isNull);
    }
    expect(NoteFacts(note('review')).unplaced, isTrue);
    expect(NoteFacts(note('left')).unplaced, isFalse);
    final placed = NoteFacts(note(null));
    expect(placed.elsewhere, isFalse);
    expect(placed.location, 'Chapter 2');
    expect(placed.passage, isNotNull);
    expect(savedTarget(placed.note), isNotNull);
  });

  test('only a note placed in this edition is highlighted', () {
    ChapterStyle style(String? placement) => ChapterStyle(
      'The ferry left at dawn.',
      const [],
      href: 'a',
      annotations: [
        Annotation.fromJson({
          ...note(placement),
          'href': 'a',
          'chapter': 2,
          'start': 4,
          'end': 9,
          'createdAt': 1,
        }),
      ],
    );
    expect(style(null).overlap(4, 9), isNotNull);
    expect(style('review').overlap(4, 9), isNull);
    expect(style('left').overlap(4, 9), isNull);
  });

  test('a paragraph keeps its exact place in the chapter', () {
    const source = 'Arrival\n\n  The ferry left. \n \nNobody turned.';
    final found = paragraphsOf(source);
    expect(found.map((p) => p.text), [
      'Arrival',
      'The ferry left.',
      'Nobody turned.',
    ]);
    for (final p in found) {
      expect(source.substring(p.start, p.end), p.text);
    }
  });
}
