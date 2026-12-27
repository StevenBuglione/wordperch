import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/last_opened.dart';

void main() {
  const minute = 60000;

  test('a film counts once a little of it was watched', () {
    expect(filmStop(minute ~/ 2, 112 * minute), FilmStop.early);
    expect(filmStop(minute, 112 * minute), FilmStop.midway);
    expect(filmStop(4000, 180000), FilmStop.midway);
    expect(filmStop(107 * minute, 112 * minute), FilmStop.finished);
    expect(filmStop(2 * minute, null), FilmStop.midway);
  });

  test('whichever was opened last is the one shown', () {
    expect(filmIsLast(film: 20, book: 10), isTrue);
    expect(filmIsLast(film: 10, book: 20), isFalse);
    expect(filmIsLast(film: 10), isTrue);
    expect(filmIsLast(film: null, book: 20), isFalse);
    expect(filmIsLast(film: 20, book: 10, aside: 20), isFalse);
    expect(filmIsLast(film: 21, book: 10, aside: 20), isTrue);
  });
}
