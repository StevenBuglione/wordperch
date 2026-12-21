import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/experiments/catalog/tours.dart';
import 'package:wordperch_playground/experiments/features/notebook/document_view.dart';
import 'package:wordperch_playground/experiments/features/notebook/study_review.dart';
import 'package:wordperch_playground/experiments/features/notebook/table_view.dart';
import 'package:wordperch_playground/experiments/features/notebook/voice_editor.dart';
import 'package:wordperch_playground/experiments/playground.dart';
import 'package:wordperch_playground/experiments/presets.dart';

import 'library_test.dart' show click;
import 'review_test.dart' show start, button, checkpoint;

void main() {
  testWidgets('Coach, source and answer stay on one ungraded card', (t) async {
    await checkpoint(t, Display.small, 'note-37');
    expect(button('Got it'), findsNothing);
    expect(find.text('Help me think it through.'), findsOneWidget);
    await click(t, 'Challenge me');
    expect(find.text('What should I question?'), findsOneWidget);
    await click(t, 'See source');
    expect(find.text('Your note'), findsOneWidget);
    await click(t, 'Back to card');
    expect(button('Got it'), findsOneWidget);
  });
  test('five tours keep private documents off TV', () {
    expect(noteStops, hasLength(40));
    expect(noteStops.map((s) => s.$1).toSet(), hasLength(5));
    expect(frameFor(Display.tv, 'note-03'), Display.phone);
    expect(frameFor(Display.tv, 'note-34'), Display.tv);
  });
  for (final d in Display.values) {
    testWidgets('${d.name} Notebook checkpoints', (t) async {
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.resetPhysicalSize);
      addTearDown(t.view.resetDevicePixelRatio);
      for (final (i, _) in noteStops.indexed) {
        final name = stepId('note', i), frame = frameFor(d, name);
        t.view.physicalSize = Size(frame.w, frame.h);
        await t.pumpWidget(
          Playground(
            d,
            Scene.home,
            key: UniqueKey(),
            checkpoint: name,
            still: true,
          ),
        );
        await t.pumpAndSettle();
        expect(t.takeException(), isNull, reason: '${d.name} $name');
        if (i == 6) expect(find.byType(EvidenceTable), findsOneWidget);
        if (i == 11) expect(find.byType(VoiceEditor), findsOneWidget);
        if (i == 17) expect(find.text('A promise kept'), findsWidgets);
        if (i == 37) {
          expect(button('Challenge me'), findsOneWidget);
          expect(button('Got it'), findsNothing);
          expect(
            find.text(
              frame.couch
                  ? 'He stayed past his watch, keeping his promise to Mara.'
                  : 'He stayed past his watch without being asked.',
            ),
            frame.w >= 960 || frame.short ? findsOneWidget : findsNothing,
          );
        }
        if (i == 34) expect(button('Hint'), findsOneWidget);
        if (frame.couch && i == 36) {
          expect(find.text('One interpretation'), findsOneWidget);
          expect(find.text('Chapter 6   ·   The River Gate'), findsOneWidget);
        }
        if (i == 35) expect(find.byType(StudyReview), findsOneWidget);
        if (frame.couch) {
          expect(find.byType(DocumentView), findsNothing);
        }
      }
    });
  }
  testWidgets('start in a blank editor and review an edit with no script', (
    t,
  ) async {
    await start(t, Display.web, Scene.blank, still: true);
    await click(t, 'Ask');
    await click(t, 'Start voice editor');
    await click(t, 'Make a section');
    await click(t, 'Apply selected');
    expect(button('Undo last edit'), findsOneWidget);
    await click(t, 'Undo last edit');
    await click(t, 'End voice preview');
    await click(t, 'Close panel');
    expect(find.byType(DocumentView), findsOneWidget);
  });
}
