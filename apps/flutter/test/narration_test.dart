import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/experiments/app/destination.dart';
import 'package:wordperch_playground/experiments/features/reader/narration.dart';
import 'package:wordperch_playground/presets.dart';

import 'library_test.dart' show click, visit;
import 'review_test.dart' show button;

void main() {
  test(
    'narration starts paused and preserves the exact position per track',
    () {
      final model = Narration();
      addTearDown(model.dispose);
      model.load(0, 0, 1800);
      expect(model.playing, isFalse);
      model.rate = 1;
      model.toggle();
      for (var i = 0; i < 4; i++) {
        model.tick();
      }
      expect(model.seconds, 5);
      model.mark();
      expect(model.marked, isTrue);
      model.load(0, 1, 600);
      expect(model.seconds, 0);
      expect(model.playing, isFalse);
      expect(model.marked, isFalse);
      model.seek(1000);
      expect(model.seconds, 600);
      model.load(0, 0, 1800);
      expect(model.seconds, 5);
      expect(model.marked, isTrue);
      model.seek(-50);
      expect(model.seconds, 0);
      model.setTimer(1);
      model.toggle();
      for (var i = 0; i < 900; i++) {
        model.tick();
      }
      expect(model.playing, isFalse);
      expect(model.sleep, 0);
      model.setTimer(3);
      model.seek(1799);
      model.toggle();
      model.tick();
      expect(model.playing, isFalse);
      expect(model.seconds, 1800);
      expect(model.sleep, 0);
    },
  );
  for (final d in [
    Display.small,
    Display.landscape,
    Display.tablet,
    Display.web,
    Display.tv,
  ]) {
    testWidgets('${d.name} choose a recording, seek and change tracks', (
      t,
    ) async {
      await visit(t, d, Destination.audio);
      await click(t, 'Play');
      expect(button('Play'), findsOneWidget);
      await click(t, 'Play');
      await t.pump(const Duration(seconds: 1));
      await click(t, 'Pause');
      await click(t, 'Next phrase');
      expect(find.text('0:11'), findsOneWidget);
      await click(t, 'Contents');
      await click(t, 'Open water');
      expect(find.text('0:00'), findsOneWidget);
      await click(t, 'Playback settings');
      await click(t, 'Sleep timer');
      await click(t, '15 minutes');
      await click(t, 'Done');
      expect(find.text('15 minutes'), findsOneWidget);
    });
    testWidgets('${d.name} find a character, follow the evidence and return', (
      t,
    ) async {
      await visit(t, d, Destination.sceneBio);
      await click(t, 'A map that tells time');
      expect(button('Open chapter'), findsOneWidget);
      await click(t, 'Back');
      expect(button('Relationships'), findsOneWidget);
    });
  }
}
