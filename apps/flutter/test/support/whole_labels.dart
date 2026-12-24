import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/front/parts.dart';

const everyTextSize = [
  1.0,
  1.1,
  1.15,
  1.2,
  1.25,
  1.3,
  1.5,
  1.7,
  2.0,
  2.4,
  53 / 17,
];

void expectWholeLabels(WidgetTester tester, {double edge = 402}) {
  final buttons = find.byType(FrontButton).evaluate().toList();
  expect(buttons, isNotEmpty);
  for (final button in buttons) {
    final one = find.byElementPredicate((e) => e == button);
    final label = (button.widget as FrontButton).label;
    final drawn = tester.renderObject<RenderParagraph>(
      find.descendant(of: one, matching: find.text(label)),
    );
    for (final word in RegExp(r'\S+').allMatches(label)) {
      final lines = {
        for (final box in drawn.getBoxesForSelection(
          TextSelection(baseOffset: word.start, extentOffset: word.end),
        ))
          box.top.round(),
      };
      expect(lines, hasLength(1), reason: '“${word[0]}” of “$label” is broken');
    }
    final place = tester.getRect(one);
    expect(place.left, greaterThanOrEqualTo(0), reason: label);
    expect(place.right, lessThanOrEqualTo(edge), reason: label);
  }
}
