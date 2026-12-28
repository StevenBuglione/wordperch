import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/book_labels.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/reading_time.dart';

void main() {
  const words = ReaderStrings('es');

  test('One minute or one hour is told in the singular', () {
    expect(timeLeft(words, spelledTime(words, 1)), startsWith('Queda 1'));
    expect(timeLeft(words, spelledTime(words, 60)), startsWith('Queda 1'));
    expect(bookTimeLeft(words, 1), startsWith('queda aprox. 1'));
    expect(words.readerHoldMinutesLeft(1, 1), '1 min restante');
  });

  test('Anything longer is told in the plural', () {
    expect(timeLeft(words, spelledTime(words, 12)), startsWith('Quedan 12'));
    expect(timeLeft(words, spelledTime(words, 600)), startsWith('Quedan 10'));
    expect(bookTimeLeft(words, 28), startsWith('quedan aprox. 28'));
    expect(words.readerHoldMinutesLeft(2, 2), '2 min restantes');
  });
}
