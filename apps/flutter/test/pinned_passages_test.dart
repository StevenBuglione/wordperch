import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/experiments/features/notebook/document_view.dart';
import 'package:wordperch_playground/experiments/features/notebook/note.dart';
import 'package:wordperch_playground/experiments/features/notebook/pinned_passages.dart';
import 'package:wordperch_playground/presets.dart';

import 'library_test.dart' show click;
import 'review_test.dart' show button, checkpoint;

void main() {
  const first = (book: 0, chapter: 1, words: 'At the ferry.');
  const second = (book: 1, chapter: 2, words: 'When the bell rang.');
  test('two distinct draft pins never edit a manuscript', () {
    final n = Note('Draft', 'Text');
    addTearDown(n.dispose);
    final before = n.current;
    n
      ..pin((book: 0, chapter: 1, words: ' '))
      ..pin(first)
      ..pin(first)
      ..pin(second)
      ..pin((book: 0, chapter: 1, words: 'A third.'));
    expect(n.pins.value, [first, second]);
    n.unpin(first);
    expect(n.pins.value, [second]);
    expect(n.current, before);
  });
  testWidgets('pinning a source leaves the editor intact until Insert', (
    t,
  ) async {
    await checkpoint(t, Display.web, 'note-22');
    final note = t.widget<DocumentView>(find.byType(DocumentView)).note;
    expect(find.text('Linked here'), findsOneWidget);
    expect(button('Open A promise kept'), findsOneWidget);
    expect(find.text('Related'), findsNothing);
    expect(button('Link a note'), findsOneWidget);
    final before = note.current;
    await click(t, 'Pin above my writing');
    expect(note.pins.value.single.words, note.source);
    await click(t, 'Close panel');
    expect(note.current, before);
    await click(t, 'Insert passage');
    expect(note.document, isNot(before.document));
    final inserted = note.current;
    await click(t, 'Unpin passage');
    expect(note.current, inserted);
    expect(note.pins.value, isEmpty);
    expect(find.text('Related'), findsNothing);
    await click(t, 'Previous note');
    expect(
      t.widget<DocumentView>(find.byType(DocumentView)).note.name,
      'A promise kept',
    );
    expect(button('Previous note'), findsNothing);
  });
  testWidgets('a narrow editor switches pins, a wide one shows both', (
    t,
  ) async {
    final n = Note('Test', 'Body')
      ..pin(first)
      ..pin(second);
    addTearDown(n.dispose);
    Widget tray(double width) => MaterialApp(
      home: Scaffold(
        body: SizedBox(width: width, child: PinnedPassages(n, short: false)),
      ),
    );
    await t.pumpWidget(tray(320));
    expect(find.text(second.words), findsOneWidget);
    expect(find.text(first.words), findsNothing);
    await click(t, 'Switch pinned passage');
    expect(find.text(first.words), findsOneWidget);
    await t.pumpWidget(tray(650));
    expect(find.text(first.words), findsOneWidget);
    expect(find.text(second.words), findsOneWidget);
    expect(button('Switch pinned passage'), findsNothing);
    await click(t, 'Unpin passage');
    expect(n.pins.value, [second]);
  });
  testWidgets('the saved collection reopens in search and exits to all notes', (
    t,
  ) async {
    await checkpoint(t, Display.phone, 'note-23');
    expect(find.text('Time and trust'), findsOneWidget);
    expect(find.text('Search notes and passages'), findsOneWidget);
    expect(button('Review cards'), findsNothing);
    await click(t, 'All notes');
    expect(find.text('Search notes and passages'), findsNothing);
    expect(button('Review cards'), findsOneWidget);
  });
}
