import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/experiments/app/destination.dart';
import 'package:wordperch_playground/experiments/features/accounts/account_routes.dart';
import 'package:wordperch_playground/experiments/features/notebook/note.dart';
import 'package:wordperch_playground/experiments/features/notebook/note_tools.dart';
import 'package:wordperch_playground/presets.dart';

import 'library_test.dart' show click, visit;
import 'review_test.dart' show button;

void main() {
  test('limited rewrite, renamed draft, restore and resync', () {
    final n = Note('First', 'Intro\nmap   and\nkey\nEnd')..synced = true;
    n.body.selection = const TextSelection(baseOffset: 19, extentOffset: 6);
    final suggestion = n.proposal();
    expect(suggestion, 'Intro\nMap and key.\nEnd');
    expect(n.synced, isTrue);
    n.revise(suggestion, name: 'Second');
    expect(n.synced, isFalse);
    expect(n.title.text, 'Second');
    n.restore();
    expect(n.title.text, 'First');
    expect(n.body.text, 'Intro\nmap   and\nkey\nEnd');
    n.dispose();
  });
  test('exports escape quotes, line breaks and honor private note opt in', () {
    final n = Note('Key', 'private', 0, 6, 'a "key"\nnext');
    expect(
      jsonDecode(n.export('River', OutputFormat.json, includeNotes: false)),
      ['River', n.source],
    );
    expect(
      n.export('River', OutputFormat.csv, includeNotes: true),
      '"River","a ""key""\nnext","private"',
    );
    expect(
      n.export('River', OutputFormat.markdown, includeNotes: false),
      isNot(contains('private')),
    );
    n.dispose();
  });
  for (final d in Display.values) {
    testWidgets('${d.name} note tools and private handoff', (t) async {
      for (final dest in noteTools) {
        await visit(t, d, dest);
        expect(t.takeException(), isNull, reason: dest.name);
        if (d.couch && dest.personal) {
          expect(find.byType(PrivateHandoff), findsOneWidget);
          expect(find.byType(NoteTools), findsNothing);
        }
      }
    });
  }
  testWidgets('review suggested wording from settings and use the same draft', (
    t,
  ) async {
    await visit(t, Display.web, Destination.notePrefs);
    await click(t, 'Note suggestions');
    await click(t, 'Review changes');
    await click(t, 'Also change the title');
    await click(t, 'Apply wording');
    expect(find.text('When waiting means trust'), findsOneWidget);
  });
  testWidgets('export selection and inspect JSON', (t) async {
    await visit(t, Display.phone, Destination.highlights);
    await click(t, 'Filter highlights');
    await click(t, 'Export');
    expect(find.textContaining('1 passage'), findsOneWidget);
    await click(t, 'JSON');
    await click(t, 'Preview JSON');
    expect(find.byType(SelectableText), findsOneWidget);
  });
  testWidgets('TV cards reveal and retry then finish', (t) async {
    await visit(t, Display.tv, Destination.due);
    for (final label in [
      'Show answer',
      'Try again',
      'Show answer',
      'Next card',
      'Show answer',
      'Finish',
    ]) {
      await click(t, label);
    }
    expect(button('Done'), findsOneWidget);
  });
}
