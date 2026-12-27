import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/special_day.dart';

SpecialDay _day(
  String title,
  String starts,
  String ends, {
  bool yearly = false,
}) => SpecialDay.read({
  'id': 'date-$title',
  'title': title,
  'starts': starts,
  'ends': ends,
  'words': const <String>[],
  'yearly': yearly,
  'off': false,
});

void main() {
  final today = DateTime(2026, 12, 26, 23, 30);

  test('the next day comes first and a past one last', () {
    final days = SpecialDay.inOrder([
      _day('long ago', '2020-01-05', '2020-01-05'),
      _day('past', '2026-12-25', '2026-12-25'),
      _day('birthday', '1990-05-04', '1990-05-04', yearly: true),
      _day('running', '2026-12-20', '2026-12-26'),
      _day('new year', '2024-12-30', '2025-01-02', yearly: true),
    ], today);
    expect(days.map((d) => d.title), [
      'running',
      'new year',
      'birthday',
      'past',
      'long ago',
    ]);
  });

  test('a leap day is on February 28 in other years', () {
    final leap = _day('leap', '2024-02-29', '2024-02-29', yearly: true);
    expect(leap.next(today), DateTime.utc(2027, 2, 28));
    expect(leap.next(DateTime(2028, 2)), DateTime.utc(2028, 2, 29));
  });

  test('a longer date keeps its length when it moves', () {
    final week = _day('week', '2026-03-27', '2026-04-02');
    final moved = week.moved(DateTime(2027, 10, 30));
    expect(moved.sent, {
      'title': 'week',
      'starts': '2027-10-30',
      'ends': '2027-11-05',
      'yearly': false,
    });
  });

  test('a name has 2 to 40 letters', () {
    expect(SpecialDay.named(' a '), isFalse);
    expect(SpecialDay.named('Mo'), isTrue);
    expect(SpecialDay.named('a' * 41), isFalse);
  });
}
