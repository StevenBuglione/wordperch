import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/tokens.dart';

import 'made_at.dart';
import 'page_measure.dart';

const _notTitles = {
  'lib/reader/admin/recovery_key.dart': 'the key itself',
  'lib/reader/focus/word.dart': 'one word of the book fills the page',
  'lib/reader/focus/chapter_turn.dart': 'the last word of a chapter',
};

final _words = RegExp(r'\p{L}{2}', unicode: true);

SemanticsNode? _readOut(RenderObject? part) {
  var above = part;
  var node = above?.debugSemantics;
  while (above != null && (node == null || node.isMergedIntoParent)) {
    above = above.parent;
    node = above?.debugSemantics;
  }
  return node;
}

bool _leftOut(Widget widget) => switch (widget) {
  ExcludeSemantics(:final excluding) => excluding,
  Semantics(:final excludeSemantics) => excludeSemantics,
  _ => false,
};

int _weight(TextStyle style) =>
    style.fontVariations
        ?.where((one) => one.axis == 'wght')
        .firstOrNull
        ?.value
        .round() ??
    style.fontWeight?.value ??
    400;

bool _large(TextStyle? style) =>
    style != null &&
    (style.fontSize ?? 0) >= PhoneText.heading.size &&
    _weight(style) >= 600;

Set<String> plainTitles(WidgetTester tester) {
  final found = <String>{};
  final screen = Offset.zero & tester.view.physicalSize;

  void visit(Element element) {
    if (hidden(element) || _leftOut(element.widget)) return;
    if (element.widget case RichText(
      :final text,
    ) when _large(text.style) && _words.hasMatch(text.toPlainText())) {
      final place = placeOf(element);
      if (place == null || !screen.overlaps(place)) return;
      if (!(ModalRoute.of(element)?.isCurrent ?? true)) return;
      final made = madeAt(element);
      if (_notTitles.containsKey(made.split(':').first)) return;
      final node = _readOut(element.renderObject);
      if (node == null) return;
      final told = node.getSemanticsData().flagsCollection;
      if (told.isHeader || told.isButton || told.isTextField || told.isLink) {
        return;
      }
      found.add('“${text.toPlainText()}” at $made is no heading');
    }
    element.visitChildren(visit);
  }

  tester.binding.rootElement!.visitChildren(visit);
  return found;
}
