import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/hold_menu.dart';
import 'package:wordperch_playground/ui/press.dart';

import 'support/page_look.dart';

void main() {
  Future<List<Look>> corners(WidgetTester tester, Widget child) async {
    await tester.pumpWidget(
      MaterialApp(
        home: Center(child: SizedBox(width: 200, height: 80, child: child)),
      ),
    );
    return [
      for (final look in PageLook(tester).found)
        if (look.kind == 'corner') look,
    ];
  }

  testWidgets('A corner on a button that can be held belongs to its page', (
    tester,
  ) async {
    final found = await corners(
      tester,
      Press('Button', () {}, const SizedBox(), onLongPress: () {}, radius: 13),
    );
    expect(found.map((look) => look.value), contains('13'));
    for (final look in found) {
      expect(look.owner, startsWith('test/made_at_test.dart:'));
    }
  });

  testWidgets('A corner inside a held area belongs to whoever drew it', (
    tester,
  ) async {
    final found = await corners(
      tester,
      HoldMenu(
        open: () {},
        child: DecoratedBox(
          decoration: BoxDecoration(borderRadius: BorderRadius.circular(13)),
          child: const SizedBox.expand(),
        ),
      ),
    );
    expect(found.single.value, '13');
    expect(found.single.owner, startsWith('test/made_at_test.dart:'));
  });
}
