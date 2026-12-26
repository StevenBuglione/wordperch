import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/note_facts.dart';
import 'package:wordperch_playground/reader/wide/notes.dart';

import 'support/phone_tour.dart';

NoteFacts _note(String id, DateTime made, {String book = 'one'}) => NoteFacts({
  'id': id,
  'bookId': book,
  'bookTitle': 'Tide',
  'quote': 'Words of $id',
  'body': '',
  'createdAt': made.millisecondsSinceEpoch ~/ 1000,
});

void main() {
  setUpAll(PhoneTour.loadFonts);

  final now = DateTime.now();

  test('the newest notes of the book come first, and never more than six', () {
    final notes = [
      for (var day = 9; day > 0; day--)
        _note('$day', now.subtract(Duration(days: day))),
      _note('other', now, book: 'two'),
    ];
    expect(LatestNotes.chosen(notes, 'one').map((note) => note.id), [
      '1',
      '2',
      '3',
      '4',
      '5',
      '6',
    ]);
    expect(LatestNotes.chosen(notes, 'three').first.id, 'other');
  });

  testWidgets(
    'a note says the day it was made and opens',
    (tester) =>
        PhoneTour.run(tester, screen: const Size(1194, 834), (tour) async {
          final opened = <String>[];
          await tour.panel(
            LatestNotes(
              [_note('new', now)],
              book: 'one',
              open: (note) => opened.add(note.id),
            ),
          );
          expect(find.text('Today'), findsOneWidget);
          await tester.tap(find.text('“Words of new”'));
          expect(opened, ['new']);
        }),
  );
}
