import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/tones.dart';

import 'support/phone_tour.dart';

double _contrast(Color words, Color behind) {
  final a = words.computeLuminance() + .05, b = behind.computeLuminance() + .05;
  return a > b ? a / b : b / a;
}

List<Color> _colors(InlineSpan passage) {
  final found = <Color>[];
  void read(InlineSpan span, Color? outer) {
    if (span is! TextSpan) return;
    final color = span.style?.color ?? outer;
    if (span.text?.trim().isNotEmpty ?? false) found.add(color!);
    span.children?.forEach((child) => read(child, color));
  }

  read(passage, null);
  return found;
}

void main() {
  for (final (appearance, tones) in [
    ('PAPER', Tones.paper),
    ('DARK', Tones.phoneDark),
  ]) {
    testWidgets('what Find shows of the book can be read in $appearance', (
      tester,
    ) async {
      await PhoneTour.run(
        tester,
        screen: const Size(402, 874),
        appearance: appearance,
        (tour) async {
          await tour.visit(['book', 'test']);
          await tour.settle(20);
          await tour.tapStarting('Resume');
          await tour.settle(40);
          await tester.tap(find.bySemanticsLabel('More'));
          await tour.settle(40);
          await tester.tap(find.text('Find in book'));
          await tour.settle(40);
          await tester.enterText(find.byType(TextField), 'the');
          await tour.settle(60);
          final passages = find.descendant(
            of: find.byType(ListTile),
            matching: find.byType(RichText),
          );
          final colors = [
            for (final passage in tester.renderObjectList<RenderParagraph>(
              passages,
            ))
              ..._colors(passage.text),
          ];
          expect(colors, isNotEmpty);
          for (final color in colors) {
            expect(_contrast(color, tones.raised), greaterThan(4.5));
          }
        },
      );
    });
  }
}
