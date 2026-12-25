import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/search_completions.dart';

void main() {
  List<String> whole(String term, List<String> names) => [
    for (final one in SearchCompletion.of(term, names)) one.whole,
  ];

  test('a shared word comes first, then the whole names', () {
    expect(whole('lind', ['Mae Linden', 'Olaf Linden', 'Harbour']), [
      'linden',
      'mae linden',
      'olaf linden',
    ]);
  });

  test('only the start of a word is completed', () {
    expect(whole('ind', ['Mae Linden']), isEmpty);
    expect(whole('l', ['Mae Linden']), isEmpty);
    expect(whole('mae linden', ['Mae Linden']), isEmpty);
  });

  test('the typed part is kept apart from the rest', () {
    final one = SearchCompletion.of('Lind', ['Mae Linden']).single;
    expect((one.before, one.typed, one.after), ('mae ', 'lind', 'en'));
  });
}
