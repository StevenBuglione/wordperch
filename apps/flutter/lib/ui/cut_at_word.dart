import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

class CutAtWord extends StatelessWidget {
  const CutAtWord(this.words, this.style, {required this.lines, super.key});
  final String words;
  final TextStyle style;
  final int lines;

  static const _end = '\u2026';

  String _cut(BuildContext context, double room) {
    final painter = TextPainter(
      textDirection: Directionality.of(context),
      textScaler: MediaQuery.textScalerOf(context),
      maxLines: lines,
    );
    bool fits(String words) {
      painter
        ..text = TextSpan(text: words, style: style)
        ..layout(maxWidth: math.max(0, room));
      return !painter.didExceedMaxLines;
    }

    try {
      if (fits(words)) return words;
      final parts = words.split(' ');
      for (var kept = parts.length - 1; kept > 0; kept--) {
        final shorter = parts
            .take(kept)
            .join(' ')
            .replaceFirst(RegExp(r'[\s,;:.–—-]+$'), '');
        if (fits('$shorter$_end')) return '$shorter$_end';
      }
      return words;
    } finally {
      painter.dispose();
    }
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) => Text(
      _cut(context, box.maxWidth),
      semanticsLabel: words,
      style: style,
      maxLines: lines,
      overflow: TextOverflow.ellipsis,
    ),
  );
}
