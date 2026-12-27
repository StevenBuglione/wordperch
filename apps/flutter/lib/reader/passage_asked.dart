import 'package:flutter/widgets.dart';

import '../domain/text_anchor.dart';

class PassageAsked extends InheritedWidget {
  const PassageAsked({required super.child, this.passage, super.key});
  final ({String href, ReadRange range, String quote})? passage;

  static ReadRange? rangeOf(BuildContext context, String href, String body) {
    final mark = context
        .dependOnInheritedWidgetOfExactType<PassageAsked>()
        ?.passage;
    if (mark == null || mark.href != href) return null;
    final range = mark.range;
    return anchorQuote(body, range.start, range.end) == mark.quote
        ? range
        : null;
  }

  @override
  bool updateShouldNotify(PassageAsked oldWidget) =>
      oldWidget.passage != passage;
}
