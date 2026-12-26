import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/ui/couch/standing.dart';

import 'couch.dart';
import 'page_measure.dart';

const smallestOnTv = 19.0;

class WholeWords {
  WholeWords(this.couch, {required this.names, required this.previews});
  final Couch couch;
  final Set<String> names, previews;
  final wrong = <String>{}, seen = <String>{};

  WidgetTester get _tester => couch.tester;

  void look(String page) {
    final view = _tester.view;
    final screen = Offset.zero & view.physicalSize / view.devicePixelRatio;
    void visit(Element element) {
      if (hidden(element) || element.widget is PlainCover) return;
      if (element.renderObject case final RenderParagraph words
          when element is RenderObjectElement) {
        _read(page, element, words, screen);
      }
      element.visitChildren(visit);
    }

    _tester.binding.rootElement!.visitChildren(visit);
    if (couch.lit.length > 1) wrong.add('$page: ${couch.lit} are all lit');
    if (_tester.takeException() case final error?) {
      wrong.add('$page: ${'$error'.split('\n').first}');
    }
  }

  void _read(String page, Element element, RenderParagraph drawn, Rect screen) {
    final words = drawn.text.toPlainText().trim(), place = placeOf(element);
    if (words.isEmpty || _isIcon(words) || place == null) return;
    if (!place.overlaps(screen)) return;
    if (!(ModalRoute.of(element)?.isCurrent ?? true)) return;
    seen.add(words);
    final lit =
        element.getInheritedWidgetOfExactType<Standing>()?.focused ?? false;
    final shortened = {if (!lit) ...names, ...previews}.any(words.startsWith);
    if (drawn.didExceedMaxLines && !shortened) {
      wrong.add('$page: "$words" is cut off');
    }
    if (place.left < 0 || place.right > screen.right + .5) {
      wrong.add('$page: "$words" leaves the screen');
    }
    final size = smallest(drawn.text, drawn.textScaler, 14);
    if (size < smallestOnTv) wrong.add('$page: "$words" is only $size tall');
  }

  static bool _isIcon(String words) =>
      words.runes.first >= 0xe000 && words.runes.first < 0xf900;

  static double smallest(InlineSpan span, TextScaler scaler, double around) {
    if (span is! TextSpan) return double.infinity;
    final own = span.style?.fontSize ?? around;
    return [
      if ((span.text ?? '').trim().isNotEmpty) scaler.scale(own),
      for (final child in span.children ?? const <InlineSpan>[])
        smallest(child, scaler, own),
    ].fold(double.infinity, (a, b) => a < b ? a : b);
  }
}
