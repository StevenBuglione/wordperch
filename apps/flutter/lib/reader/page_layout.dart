import 'package:collection/collection.dart';
import 'hyphenation.dart';
import 'paragraph_run.dart';
import 'chapter_style.dart';
import 'dart:math' as math;
import 'package:flutter/material.dart';
import '../domain/text_anchor.dart';

/// Page starts are always offsets in the original resource. Reflow never
/// changes a persisted offset or a citation.
class PageLayout {
  PageLayout(
    this.source,
    this.style,
    this.scaler,
    this.size, {
    this.markup,
    this.dropCaps = true,
    this.justify = false,
    this.gap,
    this.indent = 0,
    this.hyphens = const [],
    this.autoHyphens = false,
  });
  final List<int> hyphens;
  final bool autoHyphens;
  final _runs = <(int, int), ParagraphRun>{};
  final double? gap;
  final double indent;
  final ChapterStyle? markup;
  final bool dropCaps, justify;
  double get figureHeight => math.min(size.width * .62, size.height * .55);
  List<Figure> pictures(int start, int end) => [
    for (final f in markup?.figures ?? const <Figure>[])
      if (f.at >= start && (f.at < end || end == source.length && f.at == end))
        f,
  ];
  ParagraphRun run(int start, int end) {
    ParagraphRun compose(List<int> points) => ParagraphRun(
      source,
      start,
      end,
      style,
      markup,
      gap: gap,
      indent: indent,
      dropCaps: dropCaps,
      opening: markup?.firstBody ?? 0,
      hyphens: points,
    );
    if (hyphens.isEmpty) return compose(const []);
    final key = (start, end);
    final cached = _runs[key];
    if (cached != null) return cached;
    final first = lowerBound(hyphens, start + 1),
        last = lowerBound(hyphens, end + 1);
    if (first >= last) return compose(const []);
    if (_runs.length >= 12) _runs.remove(_runs.keys.first);
    return _runs[key] = wrapWithBreaks(
      start,
      hyphens.sublist(first, last),
      compose,
      (run) => measure(start, end, run),
      size.width,
    );
  }

  TextSpan span(int start, int end) => run(start, end).span;
  TextAlign get alignment => justify ? TextAlign.justify : TextAlign.start;
  final String source;
  final TextStyle style;
  final TextScaler scaler;
  final Size size;
  final List<int> _breaks = [0];

  // Reserve picture space independently of glyph offsets. A figure followed
  // by text shares a page with its neighbors when both fit.
  int _next(int start) {
    final limit = math.min(source.length, start + 8192);
    final end = validOffsets(source, start, limit) ? limit : limit - 1;
    final art = pictures(start, end);
    final cuts = <int>{start, ...art.map((f) => f.at), end}.toList()..sort();
    double room = size.height - 3;
    for (int j = 0; j + 1 < cuts.length; j++) {
      final from = cuts[j], to = cuts[j + 1];
      final before = art.any((f) => f.at == from);
      final after = to == source.length && art.any((f) => f.at == to);
      if (before || after) {
        final reserve = figureHeight;
        if (room < reserve + style.fontSize! * 1.6 && from > start) {
          return _breakBefore(start, from);
        }
        room -= reserve;
      }
      final visual = run(from, to);
      final painter = measure(from, to, visual);
      try {
        if (painter.height <= room) {
          room -= painter.height;
          continue;
        }
        double height = 0;
        for (final line in painter.computeLineMetrics()) {
          if (height + line.height > room) {
            final offset = painter
                .getPositionForOffset(Offset(0, line.baseline))
                .offset;
            final at =
                from +
                visual.sourceIndex(
                  painter.getLineBoundary(TextPosition(offset: offset)).start,
                );
            if (at > start && validOffsets(source, start, at)) {
              return _breakBefore(start, at);
            }
            break;
          }
          height += line.height;
        }
        if (from > start) return _breakBefore(start, from);
        return start + source.substring(start, end).characters.first.length;
      } finally {
        painter.dispose();
      }
    }
    return end;
  }

  int _breakBefore(int start, int at) {
    final decorations = markup;
    if (decorations == null) return at;
    for (final h in decorations.styles) {
      if (h.kind == 'heading' &&
          h.start > start &&
          h.end <= at &&
          at - h.end <= 2) {
        return h.start;
      }
    }
    return at;
  }

  TextPainter measure(int start, int end, [ParagraphRun? visual]) =>
      TextPainter(
        text: visual?.span ?? span(start, end),
        textAlign: alignment,
        textDirection: TextDirection.ltr,
        textScaler: scaler,
      )..layout(maxWidth: math.max(1, size.width - 1));

  ({int start, int end, int previous}) page(int position, {int columns = 1}) {
    assert(columns == 1 || columns == 2);
    if (source.isEmpty) return (start: 0, end: 0, previous: 0);
    while (_breaks.last <= position && _breaks.last < source.length) {
      _breaks.add(_next(_breaks.last));
    }
    final index = _breaks.lastIndexWhere(
      (v) => v <= position && v < source.length,
    );
    final i = index - index % columns;
    while (_breaks.length <= i + columns && _breaks.last < source.length) {
      _breaks.add(_next(_breaks.last));
    }
    return (
      start: _breaks[i],
      end: _breaks[math.min(i + columns, _breaks.length - 1)],
      previous: _breaks[math.max(0, i - columns)],
    );
  }
}
