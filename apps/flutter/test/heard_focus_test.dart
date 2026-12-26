import 'dart:ui' show Tristate;

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/settings/phone_rows.dart';
import 'package:wordperch_playground/reader/wide/parts.dart';
import 'package:wordperch_playground/ui/press.dart';

void main() {
  Future<void> show(WidgetTester tester, Widget child) => tester.pumpWidget(
    MaterialApp(
      home: Scaffold(body: Center(child: child)),
    ),
  );

  String heard() => find.semantics
      .byPredicate((node) => node.flagsCollection.isFocused == Tristate.isTrue)
      .evaluate()
      .map((node) => node.label)
      .join('|');

  Future<String> tab(WidgetTester tester) async {
    await tester.sendKeyEvent(LogicalKeyboardKey.tab);
    await tester.pumpAndSettle();
    return heard();
  }

  testWidgets('a screen reader hears which button and row Tab reached', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    await show(
      tester,
      Column(
        children: [
          Press('First', () {}, const SizedBox.square(dimension: 40)),
          PhoneRow('Second', onTap: () {}),
          PhoneToggle('Third', true, (_) {}),
        ],
      ),
    );
    expect(await tab(tester), 'First');
    expect(await tab(tester), 'Second');
    expect(await tab(tester), 'Third');
    handle.dispose();
  });

  testWidgets('Tab finishes one column before it starts the next', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    Widget column(String name) => Column(
      children: [
        for (final n in [1, 2])
          Press('$name$n', () {}, const SizedBox.square(dimension: 40)),
      ],
    );
    await show(tester, SideBySide([column('left'), column('right')]));
    expect(
      [for (var i = 0; i < 4; i++) await tab(tester)],
      ['left1', 'left2', 'right1', 'right2'],
    );
    handle.dispose();
  });
}
