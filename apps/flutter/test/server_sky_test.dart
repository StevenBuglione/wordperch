import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/perch/shapes.dart';
import 'package:wordperch_playground/reader/server/sky.dart';

void main() {
  Iterable<HomeSky> month() sync* {
    for (var minute = 0; minute < 30 * 1440; minute += 20) {
      final now = DateTime(2026, 12).add(Duration(minutes: minute));
      yield HomeSky(now, dark: true);
      yield HomeSky(now, dark: false);
    }
  }

  test('the moon keeps clear of the sides of the card', () {
    final seen = [for (final sky in month()) ?sky.moon];
    expect(seen, isNotEmpty);
    for (final moon in seen) {
      expect(moon.dx, inInclusiveRange(52, frameWidth - 52));
    }
  });

  test('a moon that has come up is never half transparent at night', () {
    for (final sky in month().where((sky) => sky.stars >= .3)) {
      expect(sky.moonlight, 1, reason: '${sky.now}');
    }
  });

  test('neither light ever hides behind the bird', () {
    for (final sky in month()) {
      for (final light in [?sky.sun, ?sky.moon]) {
        expect((light.dx - frameWidth / 2).abs(), greaterThanOrEqualTo(83.9));
      }
    }
  });

  test('there is no moon in broad daylight', () {
    for (final dark in [true, false]) {
      expect(HomeSky(DateTime(2026, 12, 24, 12), dark: dark).moon, isNull);
    }
  });
}
