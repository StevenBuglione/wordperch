import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/label_weight.dart';
import 'package:wordperch_playground/ui/symbol_view.dart';
import 'package:wordperch_playground/ui/typography.dart';
import 'package:wordperch_playground/ui/wp_glyph.dart';

SymbolWeight drawn(WidgetTester tester) =>
    (tester.widget<SymbolCanvas>(find.byType(SymbolCanvas).first).painter!
            as SymbolPaint)
        .drawn;

Future<void> show(WidgetTester tester, Widget child) => tester.pumpWidget(
  MaterialApp(
    home: Align(alignment: Alignment.topLeft, child: child),
  ),
);

void main() {
  for (final (name, weight) in const [
    (FontWeight.w400, SymbolWeight.regular),
    (FontWeight.w500, SymbolWeight.medium),
    (FontWeight.w600, SymbolWeight.semibold),
  ]) {
    testWidgets('an icon is as heavy as a $name label', (tester) async {
      for (final icon in const [
        WpGlyph(Icons.list, size: 20),
        SymbolView(WpSymbol.contents, size: 20),
      ]) {
        await show(
          tester,
          Row(
            children: [
              icon,
              text('Contents', 15, weight: name),
            ],
          ),
        );
        expect(drawn(tester), weight);
      }
    });
  }

  testWidgets('a label that turns bold takes its icon along', (tester) async {
    for (final bold in const [false, true, false]) {
      await show(
        tester,
        Row(
          children: [
            const WpGlyph(Icons.list, size: 20),
            text('Contents', 15, bold: bold),
          ],
        ),
      );
      expect(
        drawn(tester),
        bold ? SymbolWeight.semibold : SymbolWeight.regular,
      );
    }
  });

  testWidgets('a round button ignores the title beside it', (tester) async {
    await show(
      tester,
      Row(
        children: [
          text('The River Gate', 20, bold: true),
          GestureDetector(onTap: () {}, child: const WpGlyph(Icons.more_horiz)),
        ],
      ),
    );
    expect(drawn(tester), SymbolWeight.regular);
  });

  testWidgets('an icon in a tall column ignores the words below', (
    tester,
  ) async {
    await show(
      tester,
      Column(
        children: [
          const WpGlyph(Icons.list, size: 20),
          for (var i = 0; i < 4; i++) text('Heading', 20, bold: true),
        ],
      ),
    );
    expect(drawn(tester), SymbolWeight.regular);
  });

  testWidgets('a chosen weight wins over the label', (tester) async {
    await show(
      tester,
      Row(
        children: [
          const SymbolView(WpSymbol.contents, weight: SymbolWeight.medium),
          text('Contents', 15, bold: true),
        ],
      ),
    );
    expect(drawn(tester), SymbolWeight.medium);
  });
}
