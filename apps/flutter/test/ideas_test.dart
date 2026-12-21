import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/experiments/app/destination.dart';
import 'package:wordperch_playground/experiments/books.dart';
import 'package:wordperch_playground/experiments/features/ideas/content.dart';
import 'package:wordperch_playground/experiments/features/ideas/discovery.dart';
import 'package:wordperch_playground/presets.dart';

import 'library_test.dart' show click, visit;

void main() {
  Discovery start(Destination page) => Discovery(page, books.first, passage);
  for (final d in Display.values) {
    testWidgets('${d.name} all brainstorm destinations', (t) async {
      for (final p in Destination.values.where((v) => v.area == Area.live)) {
        await visit(t, d, p);
        expect(t.takeException(), isNull, reason: p.name);
      }
    });
  }
  test('book context and citations survive a saved trail', () {
    final original = start(Destination.ideas);
    final bond = original.child(Destination.kinship, question: 'Who is Jory?');
    expect(bond.reference, 1);
    final saved = bond.child(Destination.proof).copy();
    expect(saved.proof, 1);
    expect(saved.cite(saved.proof).$2, contains('watch'));
    expect(saved.cite(6).$2, passage);
    expect(saved.trail.first, same(saved.parent!.parent));
    expect(saved.trail.first, isNot(same(original)));
    expect(destinationFor('what if he left?'), Destination.fork);
  });
  test('each step of the workshop is reproducible outside the tour', () {
    var f = start(Destination.ideas);
    for (final (next, q) in demoTurns.skip(1)) {
      if (next != Destination.findings) {
        expect(destinationFor(q), next, reason: q);
      }
      f = f.child(next, question: q);
    }
    expect(f.trail.length, demoTurns.length);
    expect(f.loss, 5);
    expect(f.draft, contains('74'));
  });
  test('subscription assumptions and revisions are independent snapshots', () {
    final f = start(Destination.simulate);
    expect(f.revenue, 636);
    final changed = f.child(Destination.simulate, question: 'Would 5% work?');
    expect(changed.members(6), 74);
    changed.price = 18;
    final plan = changed.child(Destination.manuscript);
    final saved = plan.copy();
    plan.draft = 'a revision';
    changed.price = 2;
    expect(saved.draft, contains('74'));
    expect(saved.parent!.revenue, 1332);
    expect(f.revenue, 636);
  });
  testWidgets('edit, review, undo, save and restore a draft', (t) async {
    await visit(t, Display.web, Destination.manuscript);
    await t.enterText(find.byType(TextField).first, 'My words.');
    await click(t, 'Suggest an edit');
    await click(t, 'Apply');
    expect(find.textContaining('My words. Track'), findsOneWidget);
    await click(t, 'Undo edit');
    expect(find.text('My words.'), findsOneWidget);
    await click(t, 'Save with sources');
    await click(t, 'Save');
    await click(t, 'More ideas');
    await click(t, 'Saved discoveries');
    expect(find.textContaining('Working draft'), findsWidgets);
  });
  testWidgets(
    'trace a relationship, return through its trail and resume reading',
    (t) async {
      await visit(t, Display.phone, Destination.ideas);
      await click(t, 'Her mother');
      await click(t, 'Trace this relationship');
      await click(t, 'Timeline');
      await click(t, 'What if?');
      await click(t, 'More ideas');
      await click(t, 'Return to reading');
      expect(find.textContaining('Mara traced'), findsWidgets);
    },
  );
}
