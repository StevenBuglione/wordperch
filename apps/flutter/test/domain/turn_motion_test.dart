import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/curl_shape.dart';
import 'package:wordperch_playground/domain/turn_motion.dart';

int settle(
  double at, {
  double speed = 0,
  double caught = 0,
  double? pull,
  bool ahead = true,
  bool behind = true,
}) => TurnMotion.settle(
  at,
  pull: pull ?? at,
  speed: speed,
  caught: caught,
  ahead: ahead,
  behind: behind,
);

void main() {
  test('Letting go turns the page past halfway or on a flick', () {
    expect(settle(.3), 0);
    expect(settle(.6), 1);
    expect(settle(-.6), -1);
    expect(settle(.1, speed: 900), 1);
    expect(settle(-.1, speed: -900), -1);
  });

  test('A flick back to where the drag began turns nothing', () {
    expect(settle(.7, speed: -900), 0);
    expect(settle(-.7, speed: 900), 0);
  });

  test('Flicking again before a turn lands turns one page more', () {
    expect(settle(-.4, caught: -.6, speed: 900), 1);
    expect(settle(.4, caught: .6, speed: -900), -1);
  });

  test('The first and last pages give a little and stay', () {
    expect(settle(.1, speed: 900, ahead: false), 0);
    expect(settle(-.1, speed: -900, behind: false), 0);
    var at = 0.0;
    for (var i = 0; i < 40; i++) {
      at = TurnMotion.follow(at, .05, ahead: false, behind: true);
    }
    expect(at, inInclusiveRange(.05, .12));
  });

  test('The edge of a curling page stays under the finger', () {
    for (final grip in [0.0, .3, .72, 1.0]) {
      for (var dx = 0.0; dx <= 380; dx += 19) {
        final shape = CurlShape(
          width: 402,
          height: 874,
          turn: dx / 804,
          grip: grip,
        );
        expect(
          shape.edgeAt(402, 874, grip),
          closeTo(402 - dx, .5),
          reason: 'moved $dx, held at $grip',
        );
      }
    }
  });

  test('A page that is fully turned has left the screen', () {
    for (final grip in [0.0, .5, 1.0]) {
      final shape = CurlShape(
        width: 402,
        height: 874,
        turn: CurlShape.full,
        grip: grip,
      );
      expect((shape.tilt, shape.shade), (0, 0));
      expect(shape.axis + shape.radius, lessThan(0));
    }
  });
}
