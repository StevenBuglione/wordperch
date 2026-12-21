import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/experiments/app/destination.dart';
import 'package:wordperch_playground/experiments/ui/person_badge.dart';
import 'package:wordperch_playground/kit.dart' show Press;
import 'package:wordperch_playground/presets.dart';

import 'library_test.dart' show click, visit;
import 'review_test.dart' show button;

void main() {
  test('unknown roles use a book, never an inferred portrait', () {
    expect(StoryMark.from('missing'), StoryMark.book);
    expect(StoryMark.from('quill'), StoryMark.quill);
  });

  testWidgets(
    'full-width TV rows keep the entire focus ring inside the viewport',
    (t) async {
      await visit(t, Display.tv, Destination.xray);
      expect(t.widget<Press>(button('Mara')).grow, isFalse);
      await click(t, 'Mara');
      expect(t.widget<Press>(button('A map that tells time')).grow, isFalse);
    },
  );

  for (final d in Display.values) {
    testWidgets(
      '${d.name} short profiles keep the study path distinct from the explorer',
      (t) async {
        await visit(t, d, Destination.scenePeople);
        expect(find.text('Who’s who'), findsOneWidget);
        await click(t, 'Mara');
        await click(t, 'Connections');
        expect(
          find.text(d.split ? 'Trusts' : 'Entrusts the key to'),
          findsOneWidget,
        );
        await click(t, 'Jory');
        await click(t, 'Timeline');
        await click(t, 'Takes the key from Mara');
        expect(button('Open chapter'), findsOneWidget);
        await click(t, 'Back');
        await click(t, 'Back');
        await click(t, 'What does the key mean?');
        expect(find.text('From the book'), findsOneWidget);
        await click(t, 'Back to Jory');
        await click(t, 'Full biography');
        expect(button('Relationships'), findsOneWidget);
      },
    );
    testWidgets(
      '${d.name} switching relationship changes evidence and source',
      (t) async {
        await visit(t, d, Destination.sceneBond);
        expect(find.text('Mara & Jory'), findsOneWidget);
        await click(t, 'Chapter 7');
        expect(button('Read Chapter 7 passage'), findsOneWidget);
        await click(t, 'Family');
        expect(find.text('Mara & Elin'), findsOneWidget);
        expect(button('Read Chapter 2 passage'), findsOneWidget);
        await click(t, 'Trust');
        expect(button('Read Chapter 6 passage'), findsOneWidget);
      },
    );
    testWidgets(
      '${d.name} explorer keeps role art, biography and cited sources together',
      (t) async {
        await visit(t, d, Destination.sceneExplore);
        expect(
          t
              .widgetList<PersonBadge>(find.byType(PersonBadge))
              .map((badge) => badge.mark),
          [StoryMark.compass, StoryMark.arch, StoryMark.map],
        );
        await click(t, 'Jory');
        expect(
          t.widget<PersonBadge>(find.byType(PersonBadge)).mark,
          StoryMark.arch,
        );
        expect(button('Relationships'), findsOneWidget);
        expect(button('Gate key'), findsOneWidget);
        await click(t, 'Gate key');
        expect(find.text('Gate key'), findsOneWidget);
        await click(t, 'Back');
        await click(t, 'Browse all');
        expect(find.text('Book explorer'), findsOneWidget);
        await click(t, 'Close explorer');
        expect(button('Close explorer'), findsNothing);
      },
    );
  }

  testWidgets(
    'the same search finds a role and an object without changing categories',
    (t) async {
      await visit(t, Display.phone, Destination.sceneExplore);
      final field = find.byType(TextField);
      await t.enterText(field, 'Gatekeeper');
      await t.pumpAndSettle();
      expect(button('Jory'), findsOneWidget);
      expect(button('Mara'), findsNothing);
      await t.enterText(field, 'Gate key');
      await t.pumpAndSettle();
      expect(button('Gate key'), findsOneWidget);
      expect(button('Jory'), findsNothing);
    },
  );
}
