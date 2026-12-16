import 'dart:math' as math;
import 'package:flutter/material.dart';
import '../domain/text_anchor.dart';

/// Page starts are always offsets in the original resource. Reflow never
/// changes a persisted offset or a citation.
class PageLayout {
  PageLayout(this.source, this.style, this.scaler, this.size);
  final String source;
  final TextStyle style;
  final TextScaler scaler;
  final Size size;
  final List<int> _breaks = [0];

  int _next(int start) {
    final stop = math.min(source.length, start + 8192);
    final end = validOffsets(source, start, stop) ? stop : stop - 1;
    final p = TextPainter(
      text: TextSpan(text: source.substring(start, end), style: style),
      textDirection: TextDirection.ltr,
      textScaler: scaler,
    )..layout(maxWidth: math.max(1, size.width - 1));
    try {
      if (p.height < size.height - 2) return end;
      var height = 0.0;
      for (final line in p.computeLineMetrics()) {
        if (height + line.height > size.height - 3) {
          final offset = p
              .getPositionForOffset(Offset(0, line.baseline))
              .offset;
          final at =
              start + p.getLineBoundary(TextPosition(offset: offset)).start;
          if (at > start && validOffsets(source, start, at)) return at;
          break;
        }
        height += line.height;
      }
      return start + source.substring(start, end).characters.first.length;
    } finally {
      p.dispose();
    }
  }

  ({int start, int end, int previous}) page(int position) {
    if (source.isEmpty) return (start: 0, end: 0, previous: 0);
    while (_breaks.last <= position && _breaks.last < source.length) {
      _breaks.add(_next(_breaks.last));
    }
    final i = _breaks.lastIndexWhere((v) => v <= position && v < source.length);
    return (
      start: _breaks[i],
      end: _breaks[i + 1],
      previous: _breaks[math.max(0, i - 1)],
    );
  }
}
