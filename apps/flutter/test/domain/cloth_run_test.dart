import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/cloth_run.dart';
import 'package:wordperch_playground/domain/title_mark.dart';
import 'package:wordperch_playground/ui/book_cloth.dart';

void main() {
  final kinds = BookCloth.kin.length;
  final titles = [for (var i = 0; i < 5000; i++) 'Volume $i of the shelf'];

  test('no neighbour on the shelf wears the same cloth', () {
    final marks = clothRun(titles, BookCloth.kin);
    for (var i = 1; i < marks.length; i++) {
      final cloth = marks[i] % kinds;
      expect(BookCloth.kin[cloth], isNot(BookCloth.kin[marks[i - 1] % kinds]));
      for (var back = 1; back <= 3 && back <= i; back++) {
        expect(cloth, isNot(marks[i - back] % kinds));
      }
    }
  });

  test('a title alone keeps the cloth it always had', () {
    expect(clothRun(['The Aeneid'], BookCloth.kin), [
      titleMark('The Aeneid', kinds * 2),
    ]);
  });
}
