import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/notebook_visuals/spring.dart';

void main() {
  for (final damping in [1.0, .7]) {
    test('a spring with damping $damping settles whatever the frame rate', () {
      for (final frame in [1 / 120, 1 / 60, 1 / 20]) {
        final spring = Spring(0, damping: damping)..goal = 1;
        var time = 0.0;
        while (!spring.resting && time < 5) {
          spring.step(frame);
          time += frame;
        }
        expect(spring.value, 1);
        expect(time, lessThan(1.6));
      }
    });
  }

  test('turning back midway keeps the speed it had', () {
    final spring = Spring(0)..goal = 1;
    for (var i = 0; i < 6; i++) {
      spring.step(1 / 60);
    }
    final at = spring.value, speed = spring.speed;
    spring
      ..goal = 0
      ..step(1 / 1000);
    expect(spring.value, closeTo(at + speed / 1000, .002));
  });
}
