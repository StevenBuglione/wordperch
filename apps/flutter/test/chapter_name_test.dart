import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/book_outline.dart';

void main() {
  test('A name that carries its own number is not numbered twice', () {
    expect(saysItsNumber('Chapter 4', 4), isTrue);
    expect(saysItsNumber('4. What the Pilot Knew', 4), isTrue);
    expect(saysItsNumber('What the Pilot Knew', 4), isFalse);
  });

  test('A heading that is only the number is said like the pill says it', () {
    for (final name in [
      'Chapter XXIII',
      'CHAPTER 23.',
      'XXIII',
      'Capítulo 23',
    ]) {
      expect(onlyItsNumber(name, 23), isTrue, reason: name);
    }
    expect(onlyItsNumber('Chapter IX', 9), isTrue);
    for (final name in ['Chapter I', 'Chapter 23: Low Tide', 'Civil', '']) {
      expect(onlyItsNumber(name, 23), isFalse, reason: name);
    }
  });
}
