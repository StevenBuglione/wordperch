import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/book_line.dart';

void main() {
  final line = BookLine([900, 1300, 600, 1000]);

  test('the spans fill the line in reading order', () {
    expect(line.spans.first.start, 0);
    expect(line.spans.last.end, closeTo(1, 1e-9));
    for (var i = 1; i < line.spans.length; i++) {
      expect(line.spans[i].start, closeTo(line.spans[i - 1].end, 1e-9));
    }
  });

  test('a very short chapter can still be seen', () {
    final uneven = BookLine([10000, 1, 10000]);
    final short = uneven.spans[1];
    expect(short.end - short.start, greaterThan(.03));
  });

  test('close up, one chapter fills the line; zoomed out, the book does', () {
    for (var i = 0; i < 4; i++) {
      final close = line.place(i, i, 0);
      expect(close.start, closeTo(0, 1e-9));
      expect(close.end, closeTo(1, 1e-9));
      expect(line.window(i, 1), (start: 0.0, end: 1.0));
    }
  });

  test('zooming never looks past either end of the book', () {
    for (var i = 0; i < 4; i++) {
      for (var wide = 0.0; wide <= 1; wide += .1) {
        final view = line.window(i, wide);
        expect(view.start, greaterThanOrEqualTo(-1e-9));
        expect(view.end, lessThanOrEqualTo(1 + 1e-9));
      }
    }
  });

  test('a book of one chapter stays whole', () {
    expect(BookLine([12]).window(0, .3), (start: 0.0, end: 1.0));
  });
}
