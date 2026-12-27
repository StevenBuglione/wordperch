import 'dart:io';
import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/hand_speed.dart';

typedef Path = double Function(double ms);
typedef Touch = ({Path at, double end});

({double plain, double felt}) speeds(Touch touch, double hertz, double shift) {
  final plain = VelocityTracker.withKind(PointerDeviceKind.touch);
  final felt = HandSpeed.withKind(PointerDeviceKind.touch);
  for (var ms = shift; ms <= touch.end + .001; ms += 1000 / hertz) {
    for (final tracker in [plain, felt]) {
      tracker.addPosition(
        Duration(microseconds: (ms * 1000).round()),
        Offset(touch.at(ms) / 2, touch.at(ms)),
      );
    }
  }
  final now = felt.getVelocity().pixelsPerSecond;
  expect(now.dx, closeTo(now.dy / 2, .001));
  return (plain: plain.getVelocity().pixelsPerSecond.dy, felt: now.dy);
}

double grown(double ms, double time) =>
    math.pow(ms.clamp(0, double.infinity) / time, 2).toDouble();

final ordinary = <String, Touch>{
  for (final speed in [60, 150, 300, 700, 1500, 3000])
    'steady at $speed': (at: (ms) => speed * ms / 1000, end: 220),
  for (final far in [60, 140, 300])
    for (final time in [80.0, 140.0, 220.0])
      'flick over $far in $time ms': (
        at: (ms) => far * grown(ms, time),
        end: time,
      ),
  for (final far in [40, 90, 200])
    for (final time in [30.0, 50.0])
      'rest, then flick over $far in $time ms': (
        at: (ms) => far * grown(ms - 200, time),
        end: 200 + time,
      ),
  for (final time in [160.0, 300.0])
    'picking up speed for $time ms': (
      at: (ms) => 300 * (1 - math.cos(math.pi * ms / 2 / time)),
      end: time,
    ),
  for (final time in [240.0, 400.0])
    'coming to rest over $time ms': (
      at: (ms) => 300 * math.sin(math.pi * ms / 2 / time),
      end: time * .9,
    ),
  'there, then flicked back': (
    at: (ms) => ms < 200 ? 1.5 * ms : 300 - 1.8 * (ms - 200),
    end: 300,
  ),
};

void main() {
  for (final hertz in [60.0, 120.0]) {
    testWidgets('an ordinary touch keeps its speed at $hertz', (tester) async {
      for (final MapEntry(key: name, value: touch) in ordinary.entries) {
        for (final way in [1, -1]) {
          for (final shift in [0.0, 3.0, 6.0]) {
            final (:plain, :felt) = speeds(
              (at: (ms) => way * touch.at(ms), end: touch.end),
              hertz,
              shift,
            );
            expect(felt, closeTo(plain, .001), reason: '$name, $way, $shift');
          }
        }
      }
    });

    testWidgets('a braked touch is never turned round at $hertz', (
      tester,
    ) async {
      var turned = 0;
      for (final way in [1, -1]) {
        for (final brake in [16.0, 32.0, 48.0, 64.0, 80.0, 110.0]) {
          for (final roll in [100.0, 0.0, -20.0]) {
            final (:plain, :felt) = speeds(
              (
                at: (ms) =>
                    way *
                    (ms < 150 ? 2.6 * ms : 390 + roll * (ms - 150) / 1000),
                end: 150 + brake,
              ),
              hertz,
              0,
            );
            if (plain * way < -160) turned++;
            expect(felt * way, greaterThan(-100), reason: '$brake, $roll');
            if (plain * way > 0) expect(felt, closeTo(plain, .001));
          }
        }
      }
      expect(turned, greaterThan(6));
    });
  }

  testWidgets('every drag of the detector is measured that way', (
    tester,
  ) async {
    final told = <DragEndDetails>[];
    for (final detector in [
      HandDetector(onVerticalDragEnd: told.add, onTap: () {}),
      HandDetector(onHorizontalDragEnd: told.add),
      HandDetector(onPanEnd: told.add),
    ]) {
      await tester.pumpWidget(SizedBox.expand(child: detector));
      final raw = tester.widget<RawGestureDetector>(
        find.byType(RawGestureDetector),
      );
      for (final factory in raw.gestures.values) {
        final gesture = factory.constructor();
        factory.initializer(gesture);
        if (gesture is DragGestureRecognizer) {
          expect(
            gesture.velocityTrackerBuilder(const PointerDownEvent()),
            isA<HandSpeed>(),
          );
        }
        gesture.dispose();
      }
      await tester.dragFrom(const Offset(200, 200), const Offset(90, 100));
      await tester.pumpAndSettle();
    }
    expect(told, hasLength(3));
  });

  test('no drag reads the speed that Flutter guesses', () {
    final reads = RegExp(
      r'primaryVelocity|pixelsPerSecond|DragEndDetails|EndDetails\b.*velocity',
    );
    final wrong = <String>[];
    for (final file
        in Directory('lib')
            .listSync(recursive: true)
            .whereType<File>()
            .where((file) => file.path.endsWith('.dart'))) {
      final path = file.path.replaceAll(r'\', '/');
      if (path.startsWith('lib/experiments/') ||
          path == 'lib/ui/hand_speed.dart') {
        continue;
      }
      final code = file.readAsStringSync();
      if (code.contains('VelocityTracker.withKind(')) {
        wrong.add('$path: use HandSpeed.withKind');
      }
      if (!reads.hasMatch(code)) continue;
      if (_drags(code)) wrong.add('$path: use HandDetector');
      if (code.contains(RegExp(r'DragGestureRecognizer(\(|\.new|>\()')) &&
          !code.contains('velocityTrackerBuilder = handSpeed')) {
        wrong.add('$path: set velocityTrackerBuilder to handSpeed');
      }
      if (code.contains(RegExp(r'touch\.velocity|LongPress\w*\.velocity'))) {
        wrong.add('$path: a long press needs its own HandSpeed');
      }
    }
    expect(wrong, isEmpty);
  });
}

bool _drags(String code) {
  for (final start in RegExp(r'(?<!\w)GestureDetector\(').allMatches(code)) {
    var depth = 1, at = start.end;
    final own = StringBuffer();
    while (depth > 0 && at < code.length) {
      final letter = code[at++];
      if (')]}'.contains(letter)) depth--;
      if (depth == 1) own.write(letter);
      if ('([{'.contains(letter)) depth++;
    }
    if (RegExp(r'on(Vertical|Horizontal)DragEnd|onPanEnd').hasMatch('$own')) {
      return true;
    }
  }
  return false;
}
