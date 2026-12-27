import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/editor/manuscript_view.dart';
import 'package:wordperch_playground/ui/press.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets(
    'Tab goes from the question to the answer and on to every control',
    (tester) async {
      await PhoneTour.run(tester, screen: const Size(834, 1194), (tour) async {
        await tour.visit(['notebook']);
        await tour.tap('All highlights and notes');
        await tour.tap('The missing bridge');
        await tour.tap('Edit note');
        await tour.tap('Flashcard');
        await tester.tap(
          find.byWidgetPredicate((it) => it is TextField && it.minLines == 1),
        );
        await tour.settle(4);
        final question = FocusManager.instance.primaryFocus;
        final reached = <Rect>[];
        while (reached.length < 60) {
          await tester.sendKeyEvent(LogicalKeyboardKey.tab);
          await tour.settle(4);
          final now = FocusManager.instance.primaryFocus!;
          if (now == question) break;
          final box = now.context!.findRenderObject()! as RenderBox;
          reached.add(box.localToGlobal(Offset.zero) & box.size);
        }
        expect(FocusManager.instance.primaryFocus, question);
        final answer = tester.getRect(find.byType(ManuscriptView));
        expect(reached.first, answer);
        final close = find.byWidgetPredicate(
          (it) => it is Press && it.name == 'Close',
        );
        for (final control in [
          close,
          for (final said in const ['Save', 'Reflection', 'Library'])
            find.text(said),
        ]) {
          final at = tester.getRect(control.hitTestable().first);
          expect(
            reached.skip(1).where((one) => one.contains(at.center)),
            isNotEmpty,
            reason: '$control',
          );
        }
      });
    },
    semanticsEnabled: false,
  );

  testWidgets('the kind of note and Save are ringed for the keyboard', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: const Size(834, 1194), (tour) async {
      await tour.visit(['notebook']);
      await tour.tap('All highlights and notes');
      await tour.tap('The missing bridge');
      await tour.tap('Edit note');
      final kind = find.ancestor(
        of: find.text('Reflection'),
        matching: find.byType(DecoratedBox),
      );
      BorderSide ring() =>
          ((tester.widget<DecoratedBox>(kind.first).decoration
                          as ShapeDecoration)
                      .shape
                  as StadiumBorder)
              .side;
      expect(ring(), BorderSide.none);
      Focus.of(tester.element(find.text('Reflection'))).requestFocus();
      await tester.sendKeyEvent(LogicalKeyboardKey.shiftLeft);
      await tour.settle(4);
      expect(ring().width, 2);
      final save = find.ancestor(
        of: find.text('Save'),
        matching: find.byType(TextButton),
      );
      final style = tester.widget<TextButton>(save).style!;
      expect(style.side!.resolve({WidgetState.focused})!.width, 3);
      expect(style.side!.resolve({}), isNull);
    });
  });

  for (final from in const ['Reflection', 'question', 'answer', 'nowhere']) {
    testWidgets('Escape asks about a changed note from $from', (tester) async {
      await PhoneTour.run(tester, screen: const Size(834, 1194), (tour) async {
        await tour.visit(['notebook']);
        await tour.tap('All highlights and notes');
        await tour.tap('The missing bridge');
        await tour.tap('Edit note');
        await tour.tap('Flashcard');
        final question = find.byWidgetPredicate(
          (it) => it is TextField && it.minLines == 1,
        );
        await tester.enterText(question, 'Changed');
        await tour.settle(4);
        if (from == 'Reflection') {
          Focus.of(tester.element(find.text(from))).requestFocus();
        }
        if (from == 'answer') {
          await tester.sendKeyEvent(LogicalKeyboardKey.tab);
        }
        if (from == 'nowhere') FocusManager.instance.primaryFocus!.unfocus();
        await tour.settle(4);
        await tester.sendKeyEvent(LogicalKeyboardKey.escape);
        await tour.settle(4);
        expect(find.text('Keep writing'), findsOneWidget);
        await tour.tap('Keep writing');
        expect(tester.widget<TextField>(question).controller!.text, 'Changed');
      });
    }, semanticsEnabled: false);
  }
}
