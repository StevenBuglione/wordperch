import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/book_outline.dart';

void main() {
  test('A name that carries its own number is not numbered twice', () {
    expect(saysItsNumber('Chapter 4', 4), isTrue);
    expect(saysItsNumber('4. What the Pilot Knew', 4), isTrue);
    expect(saysItsNumber('What the Pilot Knew', 4), isFalse);
  });
}
