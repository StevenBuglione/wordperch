import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/readable_text.dart';

void main() {
  test(
    'selectable words and the choices of a question use the shared parts',
    () {
      final own = RegExp(r'\b(SelectableText|CupertinoDialogAction)\(');
      final found = [
        for (final file in Directory('lib/reader').listSync(recursive: true))
          if (file is File && file.path.endsWith('.dart'))
            if (own.hasMatch(file.readAsStringSync())) file.path,
      ];
      expect(found, isEmpty, reason: 'Use ReadableText and DialogChoice.');
    },
  );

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
