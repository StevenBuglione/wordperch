import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/focus_surroundings.dart';
import 'package:wordperch_playground/domain/focus_turn.dart';

void main() {
  test('three chapters without a touch make the next one wait', () {
    final stretch = FocusStretch();
    expect(
      [for (var i = 0; i < 4; i++) stretch.finishedChapter()].last,
      isTrue,
    );
    stretch.touched();
    expect(stretch.finishedChapter(), isFalse);
  });

  test('a heading already shown as the title is not read again', () {
    const text = 'Salt and Ink\n\nThe gate was open.';
    expect(
      text.substring(openingAfterTitle(text, 'Salt and Ink')),
      'The gate was open.',
    );
    expect(openingAfterTitle(text, 'Jory'), 0);
    expect(openingAfterTitle('Salt and Ink ran out.', 'Salt and Ink'), 0);
  });

  test('the pace starts slower and settles at the chosen speed', () {
    expect(focusEase(0), greaterThan(focusEase(4)));
    expect(focusEase(4), greaterThan(1));
    expect(focusEase(30), 1);
  });

  test('the lines around a word stop at the paragraph and at whole words', () {
    const text = 'Before it.\n\nOne two three four five six.\n\nAfter it.';
    final start = text.indexOf('three');
    final near = focusSurroundings(
      text,
      start,
      start + 5,
      before: 40,
      after: 11,
    );
    expect(near.before, 'One two');
    expect(near.after, 'four five');
  });

  test('the first word of a paragraph has nothing before it', () {
    const text = 'One two.\n\nThree four.';
    final start = text.indexOf('Three');
    final near = focusSurroundings(
      text,
      start,
      start + 5,
      before: 40,
      after: 40,
    );
    expect(near, (before: '', after: 'four.'));
  });
}
