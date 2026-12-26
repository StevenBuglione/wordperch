import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/readable_text.dart';

void main() {
  for (final browser in [true, false]) {
    testWidgets('its words are read and can be selected, browser: $browser', (
      tester,
    ) async {
      final handle = tester.ensureSemantics();
      const words = 'Jory promised to keep it lit.';
      await tester.pumpWidget(
        MaterialApp(
          home: Material(
            child: Center(child: ReadableText(words, browser: browser)),
          ),
        ),
      );
      final node = tester.getSemantics(find.byType(ReadableText));
      expect(node.flagsCollection.isTextField, !browser);
      expect(browser ? node.label : node.value, words);
      await tester.longPress(find.byType(SelectableText));
      await tester.pump();
      final field = tester.state<EditableTextState>(find.byType(EditableText));
      expect(field.textEditingValue.selection.isCollapsed, isFalse);
      handle.dispose();
    });
  }
}
