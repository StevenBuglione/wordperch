import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/genres.dart';

void main() {
  test('codes and catalogue marks are never shown as a genre', () {
    expect(genreOf(['Fic028000', 'FIC009020', 'PS3557.A35']), isNull);
    expect(genreOf(['Fic028000', 'fantasy']), 'Fantasy');
    expect(genreOf(['#tag', '813.54', 'series:Dune', 'Unknown']), isNull);
  });

  test('a trail of subjects gives its most exact name', () {
    expect(genreOf(['Fiction / Science Fiction / General']), 'Science Fiction');
    expect(genreOf(['Fiction > Fantasy > Epic Fantasy']), 'Epic Fantasy');
    expect(genreOf(['Fiction']), isNull);
  });

  test('a library heading is not a genre', () {
    expect(genreOf(['Dune (Imaginary place) -- Fiction']), isNull);
    expect(genreOf(['England, Fiction', 'HORROR']), 'Horror');
    expect(genreOf(const []), isNull);
  });
}
