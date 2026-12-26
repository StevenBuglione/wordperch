import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/catch_up.dart';
import 'package:wordperch_playground/domain/evening.dart';

void main() {
  test('nothing extra is offered to someone who read yesterday', () {
    const evening = Evening(canCatchUp: true, canTest: true);
    expect(evening.choices, isEmpty);
  });

  test('coming back brings Catch me up before Test me', () {
    const evening = Evening(
      back: CatchUpSize.line,
      chapterDone: true,
      canCatchUp: true,
      canTest: true,
      hasNotes: true,
    );
    expect(evening.choices, [EveningChoice.catchUp, EveningChoice.notes]);
  });

  test('a finished chapter brings Test me', () {
    const evening = Evening(chapterDone: true, canCatchUp: true, canTest: true);
    expect(evening.choices, [EveningChoice.testMe]);
  });

  test('a choice that is not possible is left out', () {
    const evening = Evening(back: CatchUpSize.leaf, chapterDone: true);
    expect(evening.choices, isEmpty);
    const tested = Evening(
      back: CatchUpSize.leaf,
      chapterDone: true,
      canTest: true,
    );
    expect(tested.choices, [EveningChoice.testMe]);
  });

  test('a chapter is finished at the start of the next one', () {
    expect(atChapterStart((href: 'c3', offset: 0, chapter: 3)), isTrue);
    expect(atChapterStart((href: 'c3', offset: 900, chapter: 3)), isFalse);
    expect(atChapterStart((href: 'c1', offset: 0, chapter: 1)), isFalse);
    expect(atChapterStart((href: 'x', offset: 0, chapter: null)), isFalse);
    expect(atChapterStart(null), isFalse);
  });

  test('a chapter can start in the middle of a file', () {
    const place = (href: 'part', offset: 1762, chapter: 24);
    expect(atChapterStart(place), isFalse);
    expect(atChapterStart(place, last: const BookLine('…', 23)), isTrue);
    expect(atChapterStart(place, last: const BookLine('…', 24)), isFalse);
    expect(atChapterStart(place, last: const BookLine('…', null)), isFalse);
  });

  test('last lines read as one line and show a cut beginning', () {
    expect(linesRead('  The sea was\n\ncalm. '), 'The sea was calm.');
    expect(linesRead('was calm that night.'), '… was calm that night.');
    expect(linesRead('  \n '), '');
  });
}
