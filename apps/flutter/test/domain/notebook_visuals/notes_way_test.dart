import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/notebook_visuals/note_sheet.dart';

SheetNote note(int points, {bool asked = true}) => SheetNote(
  id: 'n',
  title: 'Mara',
  points: [
    for (var i = 0; i < points; i++)
      SheetPoint('p$i', 'Line $i', question: asked && i == 0 ? 'Why?' : null),
  ],
);

void main() {
  test('trying a layout asks first and offers the other two', () {
    final now = NotesWay(kept: SheetLayout.kept, page: note(2));
    expect(now.asking, isFalse);
    expect(now.others, [SheetLayout.questions, SheetLayout.cards]);
    final tried = NotesWay(
      kept: SheetLayout.kept,
      trying: SheetLayout.cards,
      page: note(2),
    );
    expect(tried.shown, SheetLayout.cards);
    expect(tried.asking, isTrue);
    expect(tried.others, [SheetLayout.kept, SheetLayout.questions]);
    final back = NotesWay(
      kept: SheetLayout.kept,
      trying: SheetLayout.kept,
      page: note(2),
    );
    expect(back.asking, isFalse, reason: 'going back changes nothing');
  });

  test('a rule being tried shows the page as it would be', () {
    final after = note(1);
    final way = NotesWay(
      kept: SheetLayout.questions,
      page: note(2),
      trial: RuleTrial(const NoteRule('r', 'Keep it short'), after),
    );
    expect(way.picture, after);
    expect(way.asking, isTrue);
    expect(way.leftOut, 1, reason: 'a line that goes is told');
    final long = NotesWay(
      kept: SheetLayout.kept,
      page: note(2),
      trial: RuleTrial(const NoteRule('r', 'Write more'), note(9)),
    );
    expect(long.picture.points.length, 9, reason: 'all of it is seen first');
    expect(long.leftOut, 0);
  });

  test('the picture stays small and needs something to tell apart', () {
    expect(note(9).picture.points.length, SheetNote.pictured);
    expect(note(2).picture, note(2));
    expect(note(2).tellsLayouts, isTrue);
    expect(note(1).tellsLayouts, isFalse);
    expect(note(5, asked: false).tellsLayouts, isFalse);
  });

  test('a rule gives way only to a newer one', () {
    expect(const NoteRule('a', 'Write a lot').followed, isTrue);
    expect(
      const NoteRule('a', 'Write a lot', newer: 'Keep it short').followed,
      isFalse,
    );
    const elsewhere = NoteRule(
      'a',
      'Write a lot',
      newer: 'Short',
      newerIn: 'X',
    );
    expect(elsewhere.followed, isTrue, reason: 'only one book does otherwise');
  });
}
