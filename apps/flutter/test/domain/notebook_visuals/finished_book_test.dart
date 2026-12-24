import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/notebook_visuals/finished_book.dart';
import 'package:wordperch_playground/domain/notebook_visuals/note_source.dart';

const from = [NoteSource('n', NoteOrigin.wrote)];

Wondered asked(int i, {bool answered = true}) => Wondered(
  '$i',
  Statement('Why $i?', sources: from),
  answer: answered ? Statement('Because $i.', sources: from) : null,
);

void main() {
  test('an empty notebook has no sections', () {
    expect(finishedLines(FinishedBook(notes: 0), {}), isEmpty);
  });

  test('three notes make a short page with only what they support', () {
    final book = FinishedBook(
      notes: 3,
      made: const [Statement('It is about letting go.', sources: from)],
    );
    expect(book.sparse, isTrue);
    expect(finishedLines(book, {}).map((line) => line.row), [FinishedRow.made]);
  });

  test('a statement with nothing behind it is left out', () {
    final book = FinishedBook(
      notes: 9,
      made: const [
        Statement('Nobody wrote this.'),
        Statement('The reader typed this.', mine: true),
      ],
      wondered: const [
        Wondered(
          'q',
          Statement('Why?', sources: from),
          answer: Statement('A guess.'),
        ),
      ],
      changed: const [
        ChangedMind(
          'c',
          'Someone',
          Statement('One thing.', sources: from),
          Statement('Another, unsupported.'),
        ),
      ],
    );
    expect(book.made.single.words, 'The reader typed this.');
    expect(book.wondered.single.answer, isNull);
    expect(book.changed, isEmpty);
  });

  test('three hundred questions stay short until the reader asks', () {
    final book = FinishedBook(
      notes: 300,
      wondered: [for (var i = 0; i < 300; i++) asked(i, answered: i.isOdd)],
    );
    final brief = finishedLines(book, {});
    expect(brief, hasLength(6));
    expect(brief.last, (
      part: FinishedPart.wondered,
      row: FinishedRow.more,
      at: 300,
    ));
    expect(finishedLines(book, {FinishedPart.wondered}), hasLength(302));
    expect(book.wondered.first.answer, isNotNull);
    expect(book.wondered.last.answer, isNull);
  });

  test('one more than fits is shown instead of hidden behind a button', () {
    final book = FinishedBook(
      notes: 20,
      wondered: [for (var i = 0; i < 5; i++) asked(i)],
    );
    expect(
      finishedLines(book, {}).where((line) => line.row == FinishedRow.more),
      isEmpty,
    );
  });
}
