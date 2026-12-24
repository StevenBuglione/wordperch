import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/filing.dart';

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
}
