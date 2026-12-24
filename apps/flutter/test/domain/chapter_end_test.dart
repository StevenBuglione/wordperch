import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/catch_up.dart';
import 'package:wordperch_playground/domain/chapter_thoughts.dart';
import 'package:wordperch_playground/domain/kept_lines.dart';

const _doubt = BookDoubt(
  asks: 'Is the ferryman telling the truth?',
  from: BookLine('Nobody could say.', 4),
  sides: [DoubtSide('Yes', 'You said yes.'), DoubtSide('No', 'You said no.')],
  settled: BookLine('He had lied from the start.', 9),
);

KeptLine _line(int days, {int seen = 0}) => KeptLine(
  BookLine('line $days', 1),
  since: Duration(days: days),
  seen: seen,
);

void main() {
  test('a question passed by three times is never asked again', () {
    var asking = const DoubtAsking();
    for (var i = 0; i < 3; i++) {
      expect(asking.asks, isTrue);
      asking = asking.turnedPast;
    }
    expect(asking.asks, isFalse);
  });

  test('an answer starts the count again, and stopping ends it', () {
    final passed = const DoubtAsking().turnedPast.turnedPast;
    expect(passed.answered.turnedPast.asks, isTrue);
    expect(passed.stop.asks, isFalse);
    expect(passed.stop.answered.asks, isFalse);
  });

  test('an answer comes back only once the book has settled it', () {
    expect(comesBack(_doubt, side: 0, finished: 8), isFalse);
    expect(comesBack(_doubt, side: 0, finished: 9), isTrue);
    expect(comesBack(_doubt, side: null, finished: 9), isFalse);
  });

  test('a highlight returns after days, then weeks, then never', () {
    expect(_line(3).due, isFalse);
    expect(_line(4).due, isTrue);
    expect(_line(13, seen: 1).due, isFalse);
    expect(_line(14, seen: 1).due, isTrue);
    expect(_line(400, seen: 2).due, isFalse);
  });

  test('three highlights at most, the oldest first', () {
    final due = dueLines([
      for (final days in [5, 9, 2, 30, 7]) _line(days),
    ]);
    expect([for (final line in due) line.since.inDays], [30, 9, 7]);
  });

  test('the covered part begins at a pause, never inside a word', () {
    const words =
        'When the river rose, the bridge at Ostrow, old as it was, held';
    expect(
      words.substring(coverFrom(words)),
      'the bridge at Ostrow, old as it was, held'.substring(22),
    );
    const plain = 'the river carried every boat away before morning';
    final from = coverFrom(plain);
    expect(plain[from - 1], ' ');
    expect(from, inInclusiveRange(1, plain.length * .6));
    expect(coverFrom('Two words'), 0);
  });
}
