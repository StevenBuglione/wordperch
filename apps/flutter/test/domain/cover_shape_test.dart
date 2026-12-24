import 'dart:ui';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/cover_shape.dart';

void main() {
  test('an ordinary cover keeps its own shape at the same height', () {
    for (final shape in [.62, 2 / 3, .72, .8]) {
      final size = CoverShape.whole(shape, 300);
      expect(size.height, 300);
      expect(size.aspectRatio, closeTo(shape, .0001));
      expect(CoverShape.fills(shape, size.aspectRatio), isTrue);
    }
  });

  test('a very narrow or wide cover stands whole in a frame', () {
    for (final (shape, frame) in [(.4, .6), (1.0, .85), (1.5, .85)]) {
      final size = CoverShape.whole(shape, 300);
      expect(size.aspectRatio, closeTo(frame, .0001));
      expect(CoverShape.fills(shape, size.aspectRatio), isFalse);
    }
  });

  test('a cover nobody has seen yet takes the usual shape', () {
    final size = CoverShape.whole(null, 300);
    expect(size.width, closeTo(200, .01));
    expect(CoverShape.fills(null, size.aspectRatio), isTrue);
  });

  test('a cover never grows wider than the page has room for', () {
    expect(CoverShape.whole(.85, 400, most: .8).width, closeTo(320, .01));
    expect(CoverShape.whole(.62, 400, most: .8).width, closeTo(248, .01));
  });

  test('every cover stands whole in the middle of the same seat', () {
    const seat = Rect.fromLTWH(13, 6.5, 35 * CoverShape.seat, 35);
    for (final shape in [null, .5, .62, .7, .85, 1.4]) {
      final place = CoverShape.inSeat(shape, seat);
      expect(place.center.dx, closeTo(seat.center.dx, .001));
      expect(place.center.dy, closeTo(seat.center.dy, .001));
      expect(seat.inflate(.001).contains(place.topLeft), isTrue);
      expect(seat.inflate(.001).contains(place.bottomRight), isTrue);
      expect(
        place.width / place.height,
        closeTo(CoverShape.frame(shape), .0001),
      );
    }
  });
}
