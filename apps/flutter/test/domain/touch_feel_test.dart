import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/touch_feel.dart';

import '../../tool/haptics.dart';

void main() {
  test('two feelings at once become the one that says more', () {
    const now = 0;
    final turns = FeelTurns(clock: () => now);
    expect(turns.ask(TouchFeel.press), isTrue);
    expect(turns.ask(TouchFeel.open), isFalse);
    expect(turns.ask(TouchFeel.selection), isFalse);
    expect(turns.take(), TouchFeel.open);
    expect(turns.take(), isNull);
  });

  test('a lesser feeling right after another is left out', () {
    var now = 0;
    final turns = FeelTurns(clock: () => now);
    expect(turns.ask(TouchFeel.set), isTrue);
    expect(turns.take(), TouchFeel.set);
    now = 10;
    expect(turns.ask(TouchFeel.selection), isFalse);
    expect(turns.take(), isNull);
    now = FeelTurns.quiet;
    expect(turns.ask(TouchFeel.selection), isTrue);
    expect(turns.take(), TouchFeel.selection);
    now += 5;
    expect(turns.ask(TouchFeel.limit), isTrue);
  });

  test('the end of a scale feels different from a step on it', () {
    TouchFeel at(num next) => TouchFeel.at(next, low: 150, high: 600);
    expect(at(150), TouchFeel.limit);
    expect(at(310), TouchFeel.selection);
    expect(at(600), TouchFeel.limit);
  });

  test('a screen that plays a haptic itself is reported', () {
    const line = 'HapticFeedback.lightImpact();';
    expect(violations('lib/reader/page.dart', line), hasLength(1));
    expect(violations('lib/ui/haptics.dart', line), isEmpty);
  });
}
