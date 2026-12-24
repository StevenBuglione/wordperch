import 'package:material_ui/material_ui.dart';

class MarkSpan extends WidgetSpan {
  const MarkSpan({required super.child, this.wide = false})
    : super(alignment: PlaceholderAlignment.middle);
  final bool wide;
}

final _tail = RegExp(r'\S+$');

List<InlineSpan> glued(List<InlineSpan> spans, TextStyle style) {
  final out = <InlineSpan>[];
  for (final span in spans) {
    final before = out.lastOrNull;
    if (span is! MarkSpan || span.wide || before is! TextSpan) {
      out.add(span);
      continue;
    }
    final words = before.text ?? '';
    final last = _tail.firstMatch(words)?[0];
    if (last == null || last.length > 16) {
      out.add(span);
      continue;
    }
    out
      ..last = TextSpan(
        text: words.substring(0, words.length - last.length),
        style: before.style,
      )
      ..add(
        WidgetSpan(
          alignment: PlaceholderAlignment.baseline,
          baseline: TextBaseline.alphabetic,
          child: Text.rich(
            TextSpan(
              style: style,
              children: [
                TextSpan(text: last, style: before.style),
                span,
              ],
            ),
            textScaler: TextScaler.noScaling,
          ),
        ),
      );
  }
  return out;
}
