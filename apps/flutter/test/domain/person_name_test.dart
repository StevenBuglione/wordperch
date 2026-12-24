import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/person_name.dart';

void main() {
  void check(String name, String? sort, String? key, String letter) {
    final read = PersonName.of(name, sort: sort);
    expect(read.sure ? read.key : null, key, reason: name);
    expect(read.letter, letter, reason: name);
  }

  test('points out a surname only where the library gives one', () {
    check('Ruth K. le Marsh', 'le Marsh, Ruth K.', 'le Marsh', 'L');
    check('Le Marsh, Ruth', null, 'Le Marsh', 'L');
    expect(PersonName.of('Le Marsh, Ruth').shown, 'Ruth Le Marsh');
    check('Lin Mei', 'Lin, Mei', 'Lin', 'L');
    check('Jane Austen', null, null, 'A');
    check('Lin Mei', null, null, 'M');
  });

  test('files an unsure name without pretending to know it', () {
    check('Plato', null, null, 'P');
    check('Ruth K. Le Marsh', null, null, 'L');
    check('Simone de Clary', null, null, 'D');
    check('Linden writing as Cal West Mae', null, null, 'L');
    check('Ada Wren & Owen Beck', null, null, 'A');
    check('Ada Wren, Owen Beck', null, null, 'A');
    check('Martin Hale, Jr.', null, null, 'M');
    check('Ada Wren & Owen Beck', 'Wren, Ada', null, 'W');
    check('Émile Zola', 'Émile', null, 'E');
    check('李白', null, null, '#');
    check('', null, null, '#');
  });
}
