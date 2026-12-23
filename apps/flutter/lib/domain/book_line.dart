import 'dart:math' as math;

typedef LineSpan = ({double start, double end});

class BookLine {
  BookLine(List<int> lengths) : spans = _measure(lengths);
  final List<LineSpan> spans;

  static List<LineSpan> _measure(List<int> lengths) {
    final weights = [for (final n in lengths) math.max(n, 1).toDouble()];
    final total = weights.fold(0.0, (sum, n) => sum + n);
    final least = total / math.max(weights.length, 1) * .12;
    final fair = [for (final n in weights) math.max(n, least)];
    final whole = fair.fold(0.0, (sum, n) => sum + n);
    final result = <LineSpan>[];
    var at = 0.0;
    for (final n in fair) {
      result.add((start: at / whole, end: (at + n) / whole));
      at += n;
    }
    return List.unmodifiable(result);
  }

  LineSpan window(int section, double wide) {
    final span = spans[section];
    final width = span.end - span.start;
    if (width >= 1 || wide >= 1) return (start: 0, end: 1);
    final shown = math.pow(width, 1 - wide).toDouble();
    final start = span.start * (1 - shown) / (1 - width);
    return (start: start, end: start + shown);
  }

  LineSpan place(int index, int section, double wide) {
    final view = window(section, wide), span = spans[index];
    final width = view.end - view.start;
    return (
      start: (span.start - view.start) / width,
      end: (span.end - view.start) / width,
    );
  }

  double readBefore(int section) =>
      section >= spans.length ? 1 : spans[section].start;
}
