import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/filing.dart';
import 'package:wordperch_playground/domain/letter_steps.dart';

void main() {
  final steps = LetterSteps.of(['A', 'A', 'A', 'B', 'E', 'E', '#']);

  test('each letter is one stop at its first name', () {
    expect(steps.stops, [
      (letter: 'A', at: 0),
      (letter: 'B', at: 3),
      (letter: 'E', at: 4),
      (letter: '#', at: 6),
    ]);
  });

  test('letters without names are passed over', () {
    expect(steps.next(3, down: true), (letter: 'E', at: 4));
    expect(steps.next(5, down: false), (letter: 'B', at: 3));
  });

  test('there is no step beyond either end', () {
    expect(steps.next(1, down: false), isNull);
    expect(steps.next(6, down: true), isNull);
  });

  test('one letter alone and an empty list have nothing to step to', () {
    expect(LetterSteps.of(['A', 'A']).useful, isFalse);
    expect(LetterSteps.of([]).useful, isFalse);
  });

  test('accents go with their plain letter, digits to the end', () {
    expect(letterOf('élan'), 'E');
    expect(letterOf('7 seconds'), '#');
  });
}
