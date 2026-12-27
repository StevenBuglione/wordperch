import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/notebook_visuals/note_sheet.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/notebook/visual_words.dart';
import 'package:wordperch_playground/ui/cover_tint.dart';
import 'package:wordperch_playground/ui/notebook/visuals/note_sheet_view.dart';

const _tint = CoverTint(Color(0xff27506e), Color(0xff6e4327), false);

SheetNote _note(String line) => SheetNote(
  id: 'n',
  title: 'Mara',
  points: [
    SheetPoint('a', line, question: 'Why?'),
    const SheetPoint('b', 'The key is in the drawer'),
  ],
);

void main() {
  testWidgets('a note may change while its sheet is still turning', (
    tester,
  ) async {
    Future<void> show(SheetNote note, SheetLayout layout) => tester.pumpWidget(
      MaterialApp(
        home: Material(
          child: Builder(
            builder: (context) => NoteSheetView(
              note: note,
              layout: layout,
              tint: _tint,
              copy: ReaderNotebookCopy(context.words),
            ),
          ),
        ),
      ),
    );
    await show(_note('She trusts the map'), SheetLayout.kept);
    await show(_note('She trusts the map'), SheetLayout.questions);
    await tester.pump(const Duration(milliseconds: 200));
    await show(_note('She trusts the tide'), SheetLayout.questions);
    expect(tester.takeException(), isNull);
    await tester.pumpAndSettle();
    expect(find.textContaining('She trusts the tide'), findsWidgets);
    expect(find.textContaining('She trusts the map'), findsNothing);
  });
}
