import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/page_numbers.dart';

PageNumbers _numbers(Map<int, int> counts) => PageNumbers(
  lengths: const [900, 10000, 0, 25000],
  counts: counts,
  lettersPerPage: 100,
);

void main() {
  test('uncounted chapters are estimated and say so', () {
    final numbers = _numbers({1: 104});
    expect(numbers.exact, isFalse);
    expect(numbers.total, 9 + 104 + 1 + 250);
    expect(numbers.shownTotal, 360);
    expect(numbers.numberOf((section: 1, index: 0)), 10);
    expect(numbers.leftIn((section: 1, index: 101)), 2);
  });

  test('a fully counted book shows its true length', () {
    final numbers = _numbers({0: 9, 1: 104, 2: 1, 3: 253});
    expect(numbers.exact, isTrue);
    expect(numbers.shownTotal, 367);
  });

  test('every page number leads back to its own page', () {
    final numbers = _numbers({0: 9, 1: 104, 2: 1, 3: 253});
    for (var page = 1; page <= numbers.total; page++) {
      expect(numbers.numberOf(numbers.at(page)), page);
    }
    expect(numbers.at(0), (section: 0, index: 0));
    expect(numbers.at(9999), (section: 3, index: 252));
    expect(numbers.firstOf(3), 115);
  });

  test('turning pages is not a jump, and a jump offers the way back', () {
    final numbers = _numbers({0: 9, 1: 104, 2: 1, 3: 253});
    final jump = JumpBack();
    for (var page = 40; page <= 46; page++) {
      jump.see(numbers.at(page), numbers);
    }
    expect(jump.from, isNull);
    jump.see(numbers.at(300), numbers);
    expect(numbers.numberOf(jump.from!), 46);
    jump.see(numbers.at(200), numbers);
    expect(numbers.numberOf(jump.from!), 46);
    jump
      ..see(numbers.at(201), numbers)
      ..see(numbers.at(202), numbers);
    expect(jump.from, isNotNull);
    jump.see(numbers.at(203), numbers);
    expect(jump.from, isNull);
  });

  test('going back, or another view, clears the way back', () {
    final numbers = _numbers({0: 9, 1: 104, 2: 1, 3: 253});
    final jump = JumpBack()
      ..see(numbers.at(46), numbers)
      ..see(numbers.at(300), numbers)
      ..used()
      ..see(numbers.at(46), numbers);
    expect(jump.from, isNull);
    jump
      ..lookAway()
      ..see(numbers.at(120), numbers);
    expect(jump.from, isNull);
  });
}
