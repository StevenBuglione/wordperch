import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/filing.dart';
import 'package:wordperch_playground/domain/person_name.dart';

void main() {
  test('a title is filed without its article', () {
    expect(filedTitle('The Harbour Novels'), 'harbour novels');
    expect(filedTitle('A Dance to the Music'), 'dance to the music');
    expect(filedTitle('Anna Karenina'), 'anna karenina');
    expect(filedTitle('The'), 'the');
  });

  test('a letter has no accent, and the rest go under #', () {
    expect(letterOf('Émile'), 'E');
    expect(letterOf('zola'), 'Z');
    expect(letterOf('1984'), '#');
    expect(letterOf('Чехов'), '#');
    expect(letterOf(''), '#');
    expect(['#', 'B', 'A']..sort(lettersInOrder), ['A', 'B', '#']);
  });

  test('titles stand in the same order as on the server', () {
    const order = [
      'Ångström',
      'apple',
      'Echo',
      'Écho',
      'Echo Bay',
      'Échos',
      'The Éclair',
      'Eclipse',
      '“Quiet”',
      'Zoo',
      '1984',
      'Яблоки',
    ];
    expect([...order.reversed]..sort(titlesInOrder), order);
  });

  test('two spellings of a name are never the same book', () {
    expect(titlesInOrder('Echo', 'echo'), 0);
    expect(titlesInOrder('Echo', 'Écho'), isNot(0));
    expect(filedTitle('E\u0301clair'), filedTitle('Éclair'));
  });

  test('people stand by last name, whatever accents they carry', () {
    const order = [
      'Zoë Adler',
      'Owen Eck',
      'Élodie Émile',
      'Frost, Bea',
      'Ann Zorn',
    ];
    expect([...order.reversed]..sort(peopleInOrder), order);
  });
}
