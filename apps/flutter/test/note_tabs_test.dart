import 'dart:ui' show SemanticsRole, Tristate;

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/notes/strip.dart';
import 'package:wordperch_playground/ui/reader_segments.dart';

typedef _Said = ({
  SemanticsRole role,
  String label,
  bool on,
  SemanticsRole? of,
});

void main() {
  const names = ['Note', 'Explain', 'Practice'];

  Future<List<_Said>> said(WidgetTester tester, Widget control) async {
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(body: Center(child: control)),
      ),
    );
    return [
      for (final name in names)
        if (tester.getSemantics(find.bySemanticsLabel(name)) case final node)
          (
            role: node.role,
            label: node.label,
            on: node.flagsCollection.isSelected == Tristate.isTrue,
            of: node.parent?.role,
          ),
    ];
  }

  testWidgets('the parts of a note are tabs on every screen', (tester) async {
    final phone = await said(
      tester,
      ReaderSegments<String>(
        tabs: true,
        values: {for (final name in names) name: name},
        selected: 'Explain',
        choose: (_) {},
      ),
    );
    final wide = await said(tester, NoteStrip(names, 1, (_) {}));
    expect(phone, [
      for (final name in names)
        (
          role: SemanticsRole.tab,
          label: name,
          on: name == 'Explain',
          of: SemanticsRole.tabBar,
        ),
    ]);
    expect(wide, phone);
  });

  testWidgets('a choice between options is not a set of tabs', (tester) async {
    final options = await said(
      tester,
      ReaderSegments<String>(
        values: {for (final name in names) name: name},
        selected: 'Note',
        choose: (_) {},
      ),
    );
    expect(options.map((part) => part.role).toSet(), {SemanticsRole.none});
  });
}
