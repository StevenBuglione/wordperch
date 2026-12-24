import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/kept_answers.dart';
import 'package:wordperch_playground/reader/answers/doors.dart';
import 'package:wordperch_playground/reader/answers/keep.dart';
import 'package:wordperch_playground/ui/wp_glyph.dart';

import 'chat_answers_test.dart' show answered;

final button = find.byType(KeepAnswer).hitTestable();

bool marked(WidgetTester tester) =>
    tester
        .widget<WpGlyph>(
          find.descendant(of: button.last, matching: find.byType(WpGlyph)),
        )
        .icon ==
    Icons.check;

void main() {
  testWidgets('A saved answer keeps its check mark', (tester) async {
    await answered(tester, 'recap', (tour, desk) async {
      expect(marked(tester), isFalse);
      await tester.tap(button.last);
      await tour.settle(20);
      expect(marked(tester), isTrue);
      expect(find.text('Undo'), findsOneWidget);
      await tester.pump(const Duration(seconds: 20));
      await tour.settle();
      expect(find.text('Undo'), findsNothing);

      tester.platformDispatcher.textScaleFactorTestValue = 2;
      await tour.settle(20);
      expect(marked(tester), isTrue);
      tester.platformDispatcher.textScaleFactorTestValue = 1;

      unawaited(desk.open('card'));
      await tour.settle(20);
      expect(marked(tester), isFalse);
      unawaited(desk.open('recap'));
      await tour.settle(20);
      expect(marked(tester), isTrue);

      await tester.tap(button.last);
      await tour.settle(8);
      expect(find.text('In your notebook'), findsOneWidget);
      expect(find.text('Undo'), findsNothing);
    });
  });

  testWidgets('Undo takes the check mark and the note away', (tester) async {
    await answered(tester, 'recap', (tour, desk) async {
      final id = KeptAnswers.idOf(tester.widget<KeepAnswer>(button.last).id);
      final notes = desk.session.notes;
      Future<bool> saved() async =>
          (await notes.all(answeredBook(desk)!)).any((note) => note.id == id);
      await tester.tap(button.last);
      await tour.settle(20);
      expect(await saved(), isTrue);
      await tester.tap(find.text('Undo'));
      await tour.settle(20);
      expect(marked(tester), isFalse);
      expect(await saved(), isFalse);
    });
  });

  testWidgets('Undo leaves a note alone once its reader changed it', (
    tester,
  ) async {
    await answered(tester, 'recap', (tour, desk) async {
      final id = KeptAnswers.idOf(tester.widget<KeepAnswer>(button.last).id);
      final notes = desk.session.notes;
      await tester.tap(button.last);
      await tour.settle(20);
      await notes.submit({'kind': 'change', 'id': id, 'body': 'My own words'});
      await tester.tap(find.text('Undo'));
      await tour.settle(8);
      final left = await notes.all(answeredBook(desk)!);
      expect(left.firstWhere((note) => note.id == id).body, 'My own words');
      expect(marked(tester), isTrue);
      expect(find.text('Undo'), findsNothing);
    });
  });
}
