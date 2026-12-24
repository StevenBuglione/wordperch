import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/notebook/marks.dart';

const _bold = {'bold': true}, _italic = {'italic': true};

String _drawn(List<Mark> marks, int length) {
  final drawn = StringBuffer();
  for (var spot = 0; spot < length; spot++) {
    final look =
        marks.where((mark) => mark.end > spot).firstOrNull?.look ?? const {};
    drawn.write(switch ((look['bold'], look['italic'])) {
      (true, true) => 'x',
      (true, _) => 'b',
      (_, true) => 'i',
      _ => '.',
    });
  }
  return drawn.toString();
}

void main() {
  test('a style covers exactly the chosen words and comes off again', () {
    final on = marksOver(const [], 10, 3, 6, _bold);
    expect(_drawn(on, 10), '...bbb....');
    expect(_drawn(marksOver(on, 10, 3, 6, _bold), 10), '..........');
  });

  test('a style over mixed words covers them all before it comes off', () {
    final some = marksOver(const [], 10, 0, 4, _bold);
    final all = marksOver(some, 10, 2, 8, _bold);
    expect(_drawn(all, 10), 'bbbbbbbb..');
    expect(_drawn(marksOver(all, 10, 2, 8, _bold), 10), 'bb........');
  });

  test('one style leaves another alone', () {
    final slanted = marksOver(const [], 8, 0, 8, _italic);
    final both = marksOver(slanted, 8, 2, 5, _bold);
    expect(_drawn(both, 8), 'iixxxiii');
    expect(_drawn(marksOver(both, 8, 2, 5, _bold), 8), 'iiiiiiii');
  });

  test('typing before, inside and after styled words keeps their style', () {
    final marks = marksOver(const [], 11, 4, 7, _bold);
    expect(
      _drawn(marksAfter(marks, 'the red map', 'see the red map'), 15),
      '........bbb....',
    );
    expect(
      _drawn(marksAfter(marks, 'the red map', 'the raed map'), 12),
      '....bbbb....',
    );
    expect(
      _drawn(marksAfter(marks, 'the red map', 'the red maps'), 12),
      '....bbb.....',
    );
  });

  test('splitting a line and joining it again gives the same line', () {
    final marks = marksOver(const [], 12, 3, 9, _bold);
    final first = marksWithin(marks, 0, 6), second = marksWithin(marks, 6, 12);
    expect(_drawn(first, 6), '...bbb');
    expect(_drawn(second, 6), 'bbb...');
    expect(_drawn(marksJoined(first, 6, second, 6), 12), _drawn(marks, 12));
  });
}
