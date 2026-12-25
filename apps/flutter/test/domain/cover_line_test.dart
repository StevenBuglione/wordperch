import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/cover_line.dart';

void main() {
  test('what was asked for last comes first, in its own order', () async {
    var now = Duration.zero;
    final asked = <String>[];
    final answers = <String, Completer<void>>{};
    final line = CoverLine<void>(most: 2, clock: () => now);
    void ask(String name) => unawaited(
      line.ask(() {
        asked.add(name);
        return (answers[name] = Completer()).future;
      }),
    );
    for (final name in ['a1', 'a2', 'a3', 'a4']) {
      ask(name);
    }
    now += const Duration(seconds: 1);
    ask('b1');
    ask('b2');
    expect(asked, ['a1', 'a2']);
    for (final name in ['a1', 'a2', 'b1', 'b2', 'a3', 'a4']) {
      answers[name]!.complete();
      await pumpEventQueue();
    }
    expect(asked, ['a1', 'a2', 'b1', 'b2', 'a3', 'a4']);
  });

  test('a refused cover does not hold up the others', () async {
    final line = CoverLine<int>(most: 1);
    final refused = line.ask(() async => throw StateError('no'));
    final next = line.ask(() async => 7);
    await expectLater(refused, throwsStateError);
    expect(await next, 7);
  });
}
