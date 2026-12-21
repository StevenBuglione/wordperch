import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/experiments/features/notebook/document_view.dart';
import 'package:wordperch_playground/experiments/features/notebook/evidence_grid.dart';
import 'package:wordperch_playground/experiments/features/notebook/note.dart';
import 'package:wordperch_playground/experiments/features/notebook/references.dart';
import 'package:wordperch_playground/experiments/features/notebook/table_view.dart';
import 'package:wordperch_playground/experiments/presets.dart';
import 'package:wordperch_playground/ui/editor/paper.dart';

import 'library_test.dart' show click;
import 'review_test.dart' show start;

void main() {
  test(
    'a restored revision keeps marks, structured references and a complete table',
    () async {
      final n = Note('Ideas', 'Opening');
      final source = Note('First', 'A passage');
      addTearDown(n.dispose);
      addTearDown(source.dispose);
      final m = n.manuscript;
      m.select(0, 0);
      await m.mark('italic');
      await m.insert([backlink(source), EvidenceGrid.blank().block]);
      final original = n.document;
      n.checkpoint();
      n.revise('${n.body.text}\nMore', name: 'Later');
      expect(m.content.parts.first.runs.first['marks'], {'italic': true});
      await m.remove(1);
      expect(source.related([n]), isEmpty);
      n.restore();
      expect(n.document, original);
      expect(source.related([n]), {n});
      expect(n.title.text, 'Ideas');
      n.body.text = 'No protected blocks';
      expect(n.document, original);
      expect(n.body.text, Paper.decode(original).plain);
    },
  );
  test('evidence table preserves a rectangular snapshot and TSV columns', () {
    final table = EvidenceGrid.blank().paste('Tide\tMoon\tDay\r\nA\tB\r\n');
    expect(table.width, 3);
    expect(table.rows.last, ['A', 'B', '']);
    final revised = table
        .move(2, -1, row: true)
        .move(1, 1, row: false)
        .remove(0, row: false);
    expect(revised.rows[1], ['Day', 'Moon']);
    expect(EvidenceGrid.read(table.block).rows, table.rows);
    expect(table.rows[2], ['Tide', 'Moon', 'Day']);
  });
  test(
    'research snapshots keep independent sources, edges and annotations',
    () {
      final notes = [
        for (final n in ['A', 'B', 'C']) Note(n, 'About $n'),
      ];
      addTearDown(() {
        for (final n in notes) {
          n.dispose();
        }
      });
      final map = ResearchMap.of(notes, mode: VisualMode.map);
      expect(map.connect(2, 1, 'echoes'), true);
      expect(map.connect(2, 1, 'Echoes'), false);
      expect(map.connect(0, 0, 'echoes'), false);
      final restored = ResearchMap.read(
        Paper.decode(Paper([map.block]).encode()).parts.single,
      );
      expect(restored.edges, map.edges);
      expect(restored.sources, map.sources);
      expect(restored.mode, VisualMode.map);
    },
  );
  for (final d in [Display.web, Display.phone]) {
    testWidgets(
      '${d.name} insert real AppFlowy table, edit, tab and undo a row',
      (t) async {
        await start(t, d, Scene.blank, still: true);
        await click(t, 'Insert');
        await click(t, 'Table');
        expect(find.byType(EvidenceTable), findsOneWidget);
        final doc = t.widget<DocumentView>(find.byType(DocumentView)).note;
        final cells = find.descendant(
          of: find.byType(EvidenceTable),
          matching: find.byType(TextField),
        );
        expect(cells, findsNWidgets(4));
        await t.enterText(cells.at(2), 'Map');
        await t.pump();
        expect(doc.body.text, contains('Map'));
        await t.sendKeyEvent(LogicalKeyboardKey.tab);
        await t.pumpAndSettle();
        expect(t.widget<TextField>(cells.at(3)).focusNode!.hasFocus, true);
        await click(t, 'Add row');
        expect(cells, findsNWidgets(6));
        doc.manuscript.undo();
        await t.pumpAndSettle();
        expect(cells, findsNWidgets(4));
        expect(doc.body.text, contains('Map'));
      },
    );
  }
}
