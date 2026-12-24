import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/arrival.dart';
import 'package:wordperch_playground/domain/book_facts.dart';

void main() {
  test('a key says which books were chosen together', () {
    const key = ArrivalKey('wp-abcdefgh1234', 7);
    expect('$key', 'wp-abcdefgh1234-7-0');
    expect(ArrivalKey.parse('${key.next}').group, key.group);
    expect(ArrivalKey.parse('${key.next}').attempt, 1);
    expect(ArrivalKey.parse('phone-7c1e').group, 'phone-7c1e');
  });

  test('one line tells the most telling change', () {
    const fit = ArrivalFit([
      FitChange(FitKind.author, 'Mae Linden'),
      FitChange(FitKind.series, 'The Harbour Novels', number: 4),
    ]);
    expect(fit.told!.name, 'The Harbour Novels');
    expect(const ArrivalFit([]).told, isNull);
  });

  test('sizes and numbers read as people say them', () {
    expect(megabytes(2516582), '2.4');
    expect(megabytes(100), '0.1');
    expect(megabytes(0), '0.0');
    expect(megabytes(38797312), '37');
    expect(volume(4.0), '4');
    expect(volume(1.5), '1.5');
  });

  test('what is typed becomes what the server keeps', () {
    expect(factValue('authors', 'Linden, M.\n Lena Park '), [
      'Linden, M.',
      'Lena Park',
    ]);
    expect(factValue('number', '1,5'), 1.5);
    expect(factValue('title', '  '), isNull);
    expect(
      factWords(const ['Mae Linden', 'Lena Park']),
      'Mae Linden, Lena Park',
    );
    expect(factWords(3.0), '3');
  });

  test('only the ending leaves a file’s name', () {
    const file = Arrival(key: 'k', file: 'St. Ives vol.2.epub', bytes: 1);
    expect(file.name, 'St. Ives vol.2');
  });
}
