import 'package:flutter/semantics.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/corners/middles.dart';
import 'package:wordperch_playground/reader/focus/phone_frame.dart';
import 'package:wordperch_playground/ui/press.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final browser in const [false, true]) {
    final where = browser ? 'the browser' : 'the app';

    testWidgets('a screen reader starts and stops Focus in $where', (
      tester,
    ) async {
      final heard = tester.ensureSemantics();
      await PhoneTour.run(
        tester,
        screen: const Size(402, 874),
        browser: browser,
        (tour) async {
          await tour.visit(['reader', 'test']);
          await tour.steps(['Reading mode', 'Focus']);
          final frame = find.byType(PhoneFocusFrame);
          final reader = tester.widget<PhoneFocusFrame>(frame).r;

          SemanticsNode word(String label) => tester.getSemantics(
            find.descendant(
              of: frame,
              matching: find.byWidgetPredicate(
                (one) => one is Semantics && one.properties.label == label,
              ),
            ),
          );

          Future<void> act(String label, SemanticsAction action) async {
            final id = word(label).id;
            tester.semantics.performAction(
              find.semantics.byPredicate((one) => one.id == id),
              action,
            );
            await tour.settle(2);
          }

          final data = word('Play').getSemanticsData();
          expect(data.flagsCollection.isButton, isTrue);
          for (final change in const [
            SemanticsAction.increase,
            SemanticsAction.decrease,
          ]) {
            expect(data.hasAction(change), !browser);
          }

          expect(reader.playing, isFalse);
          await act('Play', SemanticsAction.tap);
          expect(reader.playing, isTrue);
          await act('Pause', SemanticsAction.tap);
          expect(reader.playing, isFalse);

          final speed = tester.widget<Press>(
            find.descendant(
              of: find.byType(FocusPaceCapsule),
              matching: find.byType(Press),
            ),
          );
          expect(speed.name, 'Playback speed, ${reader.wpm} wpm');
          if (!browser) {
            final before = reader.wpm;
            await act('Play', SemanticsAction.increase);
            expect(reader.wpm, greaterThan(before));
          }
        },
      );
      heard.dispose();
    });
  }
}
