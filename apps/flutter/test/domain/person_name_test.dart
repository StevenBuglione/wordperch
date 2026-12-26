import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/person_name.dart';

void main() {
  void check(String name, String? sort, String shown, String letter) {
    final read = PersonName.of(name, sort: sort);
    expect(read.shown, shown, reason: name);
    expect(read.letter, letter, reason: name);
  }

  test('files a name where the library says', () {
    check('Ruth K. le Marsh', 'le Marsh, Ruth K.', 'Ruth K. le Marsh', 'L');
    check('Le Marsh, Ruth', 'Le Marsh, Ruth', 'Ruth Le Marsh', 'L');
    check('Lin Mei', 'Lin, Mei', 'Lin Mei', 'L');
    check('Ada Wren & Owen Beck', 'Wren, Ada', 'Ada Wren & Owen Beck', 'W');
    check('Émile Zola', 'Émile', 'Émile Zola', 'E');
  });

  test('files a name the library gives no order for', () {
    check('Le Marsh, Ruth', null, 'Ruth Le Marsh', 'L');
    check('Jane Austen', null, 'Jane Austen', 'A');
    check('Plato', null, 'Plato', 'P');
    check('Ruth K. Le Marsh', null, 'Ruth K. Le Marsh', 'L');
    check('Simone de Clary', null, 'Simone de Clary', 'D');
    check('李白', null, '李白', '#');
    check('', null, '', '#');
  });

  test('leaves joined names as they are written', () {
    for (final (name, letter) in [
      ('Linden writing as Cal West Mae', 'L'),
      ('Ada Wren & Owen Beck', 'A'),
      ('Ada Wren, Owen Beck', 'A'),
      ('Martin Hale, Jr.', 'M'),
    ]) {
      check(name, null, name, letter);
    }
  });

  test('a person\'s letter is their own, not the one of their title', () {
    expect(
      [
        for (final name in [
          'Mr. Darcy',
          'Mrs. Bennet',
          'Lady Catherine de Bourgh',
          'Elizabeth',
          'Doña Inés',
          'Sr. Ávila',
          'Captain',
        ])
          PersonName.initial(name),
      ],
      ['D', 'B', 'C', 'E', 'I', 'Á', 'C'],
    );
  });
}
