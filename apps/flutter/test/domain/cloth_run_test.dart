import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/cloth_run.dart';
import 'package:wordperch_playground/domain/title_mark.dart';
import 'package:wordperch_playground/ui/book_cloth.dart';

void main() {
  final kinds = BookCloth.kin.length;
  final titles = [for (var i = 0; i < 5000; i++) 'Volume $i of the shelf'];
  final byTitle = [for (var i = 0; i < titles.length; i++) i];
  final byWriter = [...byTitle]
    ..sort((a, b) => (a * 37 % 311).compareTo(b * 37 % 311));

  test('touching covers never wear one cloth, by title or by writer', () {
    final marks = clothRun(titles, BookCloth.kin, [byWriter, byTitle]);
    for (final row in [byTitle, byWriter]) {
      for (var i = 1; i < row.length; i++) {
        expect(marks[row[i]] % kinds, isNot(marks[row[i - 1]] % kinds));
      }
    }
  });

  test('a book with no neighbours keeps the cloth of its title', () {
    expect(
      clothRun(
        ['The Aeneid'],
        BookCloth.kin,
        [
          [0],
        ],
      ),
      [titleMark('The Aeneid', kinds * 2)],
    );
  });
}
