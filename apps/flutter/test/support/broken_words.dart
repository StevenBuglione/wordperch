import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/artwork.dart';

import 'made_at.dart';
import 'page_measure.dart';

final _word = RegExp(r'(?<![/.:@\u200b])\b[^\s\-/·_.:@\u200b]+(?![\w/:@])');
const _drawings = 'lib/reader/helpers/pictures.dart';

bool _icon(String words) =>
    words.runes.first >= 0xe000 && words.runes.first < 0xf900;

Set<String> brokenWords(WidgetTester tester, {required int upTo}) {
  final right = tester.view.physicalSize.width / tester.view.devicePixelRatio;
  final found = <String>{};
  void read(Element element, RenderParagraph drawn) {
    final words = drawn.text.toPlainText(), place = placeOf(element);
    if (words.trim().isEmpty || _icon(words.trim()) || place == null) return;
    if (!(ModalRoute.of(element)?.isCurrent ?? true)) return;
    final at = madeAt(element);
    if (at.startsWith(_drawings)) return;
    final faded =
        !drawn.softWrap &&
        drawn.getMaxIntrinsicWidth(double.infinity) > drawn.size.width + 1;
    if (drawn.didExceedMaxLines || faded) {
      found.add('"$words" is cut off at $at');
    }
    final lane =
        Scrollable.maybeOf(element, axis: Axis.horizontal) != null &&
        place.width <= right;
    if (!lane && (place.left < -1 || place.right > right + 1)) {
      found.add('"$words" leaves the screen at $at');
    }
    if (words.contains('://')) return;
    for (final word in _word.allMatches(words)) {
      if (word.end - word.start > upTo) continue;
      final lines = drawn
          .getBoxesForSelection(
            TextSelection(baseOffset: word.start, extentOffset: word.end),
          )
          .map((box) => box.top.round());
      if (lines.isEmpty) continue;
      final (first, last) = (lines.first, lines.last);
      if (last - first > 8) found.add('"${word[0]}" is broken at $at');
    }
  }

  void visit(Element element) {
    if (hidden(element) || element.widget is PlainCover) return;
    if (element.renderObject case final RenderParagraph drawn
        when element is RenderObjectElement) {
      read(element, drawn);
    }
    element.visitChildren(visit);
  }

  tester.binding.rootElement!.visitChildren(visit);
  return found;
}
