import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/presets.dart';

import 'review_test.dart' show checkpoint;

void main() {
  testWidgets('the note editor tap target itself has a name', (t) async {
    await checkpoint(t, Display.phone, 'note-01');
    expect(
      t.getSemantics(find.bySemanticsLabel('Note editor')),
      isSemantics(label: 'Note editor', hasTapAction: true),
    );
    await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
  });

  testWidgets('quiz follow-up has a named send action', (t) async {
    await checkpoint(t, Display.phone, 'sceneHelp');
    expect(
      t.getSemantics(find.byTooltip('Send follow-up')),
      isSemantics(tooltip: 'Send follow-up', hasTapAction: true),
    );
    await expectLater(t, meetsGuideline(labeledTapTargetGuideline));
  });
}
