import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/title_mark.dart';

void main() {
  const titles = [
    'The Aeneid',
    'Meditations',
    'The Iliad',
    'The Odyssey',
    'Walden',
    'Middlemarch',
    'Emma',
    'Persuasion',
    'Silas Marner',
    'Dracula',
    'The Prince',
    'Candide',
    'Ulysses',
    'Dubliners',
    'Kim',
    'Germinal',
    '山月記',
    'Вий',
    '',
    'A',
  ];

  test('a title always gets the same mark, however it is typed', () {
    expect(titleMark('The Aeneid', 10), titleMark(' the aeneid ', 10));
    expect(titleMark('The Aeneid', 10), titleMark('The Aeneid', 10));
  });

  test('marks stay in range and spread over a shelf', () {
    final marks = [for (final title in titles) titleMark(title, 10)];
    expect(marks.every((mark) => mark >= 0 && mark < 10), isTrue);
    expect(marks.toSet().length, greaterThan(6));
  });
}
