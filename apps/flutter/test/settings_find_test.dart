import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/settings_find.dart';

void main() {
  List<String> find(String asked) => rankedSettings(asked, const [
    ('Account', 'password, sign out'),
    ('Text size', ''),
    ('Theme & text', 'dark mode, bigger letters'),
    ('Contraseña', ''),
  ], (one) => (name: one.$1, others: one.$2)).map((one) => one.$1).toList();

  test('every word has to match the start of a word', () {
    expect(find('size text'), ['Text size']);
    expect(find('ize'), isEmpty);
    expect(find('text zebra'), isEmpty);
    expect(find('   '), isEmpty);
  });

  test('a name that starts with the words comes first', () {
    expect(find('text'), ['Text size', 'Theme & text']);
    expect(find('th'), ['Theme & text']);
  });

  test('other words lead to the page and accents do not matter', () {
    expect(find('DARK'), ['Theme & text']);
    expect(find('sign out'), ['Account']);
    expect(find('contrasena'), ['Contraseña']);
  });
}
