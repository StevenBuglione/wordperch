import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/cover_title.dart';

void main() {
  test('a drawn cover keeps short titles and drops long subtitles', () {
    expect(coverTitle('Dracula'), 'Dracula');
    expect(
      coverTitle('The Voyage Out to the Farthest Islands, Being an Account'),
      'The Voyage Out to the Farthest Islands',
    );
  });
}
