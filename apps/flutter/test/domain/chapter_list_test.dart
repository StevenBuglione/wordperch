import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/chapter_list.dart';

void main() {
  int tucked(int current, int count, {bool finished = false}) =>
      chaptersTuckedAway(current: current, count: count, finished: finished);

  test('a long book opens at the chapter being read', () {
    expect(tucked(119, 200), 119);
    expect(tucked(27, 48), 27);
  });

  test('the last chapters still fill the list', () {
    expect(tucked(199, 200), 196);
    expect(tucked(198, 200), 196);
  });

  test('a book just begun shows every chapter', () {
    expect(tucked(-1, 200), 0);
    expect(tucked(0, 200), 0);
    expect(tucked(2, 200), 0);
    expect(tucked(3, 200), 3);
  });

  test('a short or finished book shows every chapter', () {
    expect(tucked(4, 5), 0);
    expect(tucked(199, 200, finished: true), 0);
    expect(tucked(0, 0), 0);
  });
}
