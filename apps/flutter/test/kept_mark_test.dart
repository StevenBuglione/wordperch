import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/kept_answers.dart';
import 'package:wordperch_playground/reader/answers/doors.dart';
import 'package:wordperch_playground/reader/answers/keep.dart';
import 'package:wordperch_playground/reader/composer/turns.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';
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

  testWidgets('A saved answer is still marked after scrolling away and back', (
    tester,
  ) async {
    await answered(tester, 'recap', (tour, desk) async {
      final now = desk.chat.messages;
      desk.chat.messages = [
        for (var i = 0; i < 4; i++)
          for (final message in now)
            {...message, 'id': 'old-$i-${message['id']}'},
        ...now,
      ];
      tester.element(find.byType(Turns)).markNeedsBuild();
      await tour.settle();
      await tester.tap(button.last);
      await tour.settle(20);
      final place = tester
          .widget<ListView>(
            find.descendant(
              of: find.byType(Turns),
              matching: find.byType(ListView),
            ),
          )
          .controller!;
      place.jumpTo(place.position.maxScrollExtent);
      await tour.settle();
      expect(find.byType(KeepAnswer, skipOffstage: false), findsNothing);
      place.jumpTo(0);
      await tour.settle();
      expect(marked(tester), isTrue);
    });
  });

  for (final keyboard in [0.0, 336.0]) {
    testWidgets('The notice leaves the buttons free, keyboard at $keyboard', (
      tester,
    ) async {
      await answered(tester, 'recap', (tour, desk) async {
        if (keyboard > 0) {
          await tester.tap(find.byType(EditableText).last);
          tester.view.viewInsets = FakeViewPadding(bottom: keyboard);
          addTearDown(tester.view.resetViewInsets);
          await tour.settle(30);
        }
        final before = tester.getRect(button.last);
        await tester.tap(button.last);
        await tour.settle(20);
        final notice = tester.getRect(
          find
              .ancestor(
                of: find.text('In your notebook'),
                matching: find.byType(GlassSurface),
              )
              .first,
        );
        final during = tester.getRect(button.last);
        expect(notice.top - during.bottom, greaterThanOrEqualTo(0));
        expect(during.top, lessThan(before.top));
        await tester.pump(const Duration(seconds: 20));
        await tour.settle();
        expect(tester.getRect(button.last).top, closeTo(before.top, 1));
      });
    });
  }

  testWidgets('A short chat stays where it is when the notice comes', (
    tester,
  ) async {
    await answered(tester, 'earlier', (tour, desk) async {
      final before = tester.getRect(button.last);
      await tester.tap(button.last);
      await tour.settle(20);
      expect(find.text('In your notebook'), findsOneWidget);
      expect(tester.getRect(button.last), before);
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
