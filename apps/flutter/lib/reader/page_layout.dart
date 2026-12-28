import 'dart:math' as math;

import 'package:collection/collection.dart';
import 'package:material_ui/material_ui.dart';

import '../data/late_letters.dart';
import '../domain/text_anchor.dart';
import '../domain/writing_direction.dart';
import 'chapter_style.dart';
import 'hyphenation.dart';
import 'page_shape.dart';
import 'paragraph_run.dart';

typedef PageLine = ({int at, double top, double bottom});

class PageLayoutCache {
  PageLayoutCache([this.current]);
  PageLayout? current;
}

class PageLayout {
  late final geometry = ChapterGeometry._(this);
  PageLayout(
    this.source,
    this.style,
    this.scaler,
    this.size, {
    ChapterStyle? markup,
    this.titleStyle,
    this.dropCaps = true,
    this.justify = false,
    this.gap,
    this.indent = 0,
    this.hyphens = const [],
    this.autoHyphens = false,
    this.shape,
  }) : _markup = markup;
  final PageShape? shape;
  final int _letters = LateLetters.joined;
  bool get stale => _letters != LateLetters.joined;
  final List<int> hyphens;
  final bool autoHyphens;
  final _runs = <(int, int), ParagraphRun>{};
  final double? gap;
  final double indent;
  ChapterStyle? _markup;
  ChapterStyle? get markup => _markup;

  void refreshHighlights(ChapterStyle? updated) {
    if (updated == null ||
        updated == _markup ||
        _markup?.sameLayout(updated) != true) {
      return;
    }
    _markup = updated;
    shape?.markup = updated;
    _runs.clear();
  }

  final bool dropCaps, justify;
  bool get pictureOnly =>
      source.trim().isEmpty && (markup?.figures.isNotEmpty ?? false);
  double get figureHeight =>
      pictureOnly ? size.height : math.min(size.width * .62, size.height * .55);
  List<Figure> pictures(int start, int end) => [
    for (final f in markup?.figures ?? const <Figure>[])
      if (f.at >= start && (f.at < end || end == source.length && f.at == end))
        f,
  ];
  ParagraphRun run(int start, int end) {
    if (shape case final shape?) {
      final key = (start, end);
      final cached = _runs[key];
      if (cached != null) return cached;
      if (_runs.length >= 12) _runs.remove(_runs.keys.first);
      return _runs[key] = ParagraphRun.shaped(
        shape,
        start,
        end,
        hyphens: shape.hyphens(start, end),
      );
    }
    ParagraphRun compose(List<int> points) => ParagraphRun(
      source,
      start,
      end,
      style,
      markup,
      titleStyle: titleStyle,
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
  final TextStyle? titleStyle;
  final TextScaler scaler;
  final Size size;
  final List<int> _breaks = [0];

  bool prepareStep(int offset, {required bool continuous, int columns = 1}) {
    if (continuous) {
      if (geometry.complete) return true;
      if (geometry._parts.isNotEmpty &&
          geometry._parts.last.end > offset &&
          geometry.bottom >= geometry.position(offset) + size.height * 1.5) {
        return true;
      }
      if (_hyphenated(geometry._parts.lastOrNull?.end ?? 0)) geometry.extend();
    } else {
      if (_holds(offset, columns)) return true;
      if (_hyphenated(_breaks.last)) _breaks.add(_next(_breaks.last));
    }
    return false;
  }

  bool _hyphenated(int start) =>
      shape?.prepareHyphens(start, math.min(source.length, start + _reach)) ??
      true;

  bool _holds(int offset, int columns) {
    if (counted) return true;
    if (_breaks.last <= offset) return false;
    final index = lowerBound(_breaks, offset + 1) - 1;
    return _breaks.length > index - index % columns + columns;
  }

  int get _reach {
    if (_breaks.length > 2) {
      final last = _breaks.last - _breaks[_breaks.length - 2];
      return math.min(_fullReach, last * 5 ~/ 4 + 160);
    }
    return _fullReach;
  }

  late final int _fullReach = () {
    final letter = scaler.scale(style.fontSize!);
    return 400 + (size.width * size.height) ~/ (letter * letter * .36);
  }();

  late final direction = WritingDirection.rightToLeft(source)
      ? TextDirection.rtl
      : TextDirection.ltr;
  bool get counted => _breaks.last == source.length;
  List<int> get starts => List.unmodifiable(_breaks.take(count));
  int get count => math.max(1, _breaks.length - 1);
  void countPage() {
    if (!counted) _breaks.add(_next(_breaks.last));
  }

  double? get lettersPerPage =>
      _breaks.length < 3 ? null : _breaks[_breaks.length - 2] / (count - 1);

  int indexOf(int offset) {
    while (_breaks.last <= offset && !counted) {
      countPage();
    }
    return (lowerBound(_breaks, offset + 1) - 1).clamp(0, count - 1);
  }

  int startOf(int index) {
    while (_breaks.length <= index + 1 && !counted) {
      countPage();
    }
    return _breaks[index.clamp(0, count - 1)];
  }

  int near(double share) {
    final at = (source.length * share).round().clamp(0, source.length);
    return validOffsets(source, at, at) ? at : at - 1;
  }

  PageLayout like(String source, ChapterStyle? markup) => PageLayout(
    source,
    style,
    scaler,
    size,
    markup: markup,
    titleStyle: titleStyle,
    dropCaps: dropCaps,
    justify: justify,
    gap: gap,
    indent: indent,
    autoHyphens: autoHyphens,
    shape: shape?.like(source, markup),
  );

  int _next(int start) {
    final around = shape;
    if (around == null) return _fill(start, start + 8192);
    for (var reach = _reach; ; reach *= 2) {
      final end = _fill(start, start + reach);
      if (end < start + reach || end == source.length) {
        return end == source.length ? end : around.blocks.pastGap(end);
      }
    }
  }

  int _fill(int start, int most) {
    final limit = math.min(source.length, most);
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

  double measureLines(
    int start,
    int end,
    ValueChanged<PageLine> visit, {
    double base = 0,
  }) {
    final art = pictures(start, end);
    final cuts = {start, ...art.map((v) => v.at), end}.toList()..sort();
    final runs = <({int at, double top, double height})>[];
    double height = 0;
    for (int i = 0; i < cuts.length - 1; i++) {
      final visual = run(cuts[i], cuts[i + 1]);
      final painter = measure(cuts[i], cuts[i + 1], visual);
      try {
        for (final line in painter.computeLineMetrics()) {
          final position = painter.getPositionForOffset(
            Offset(0, line.baseline),
          );
          final first = painter.getLineBoundary(position).start;
          runs.add((
            at: cuts[i] + visual.sourceIndex(first),
            top: height + line.baseline - line.ascent,
            height: line.height,
          ));
        }
        height += painter.height;
      } finally {
        painter.dispose();
      }
    }
    final figure = art.isEmpty
        ? 0.0
        : ((size.height - height) / art.length).clamp(0.0, figureHeight);
    for (final r in runs) {
      final top = base + r.top + art.where((v) => v.at <= r.at).length * figure;
      visit((at: r.at, top: top, bottom: top + r.height));
    }
    return height + figure * art.length;
  }

  TextPainter measure(int start, int end, [ParagraphRun? visual]) =>
      TextPainter(
        text: visual?.span ?? span(start, end),
        textAlign: alignment,
        textDirection: direction,
        textScaler: scaler,
        strutStyle: shape == null ? null : drawnLines,
      )..layout(maxWidth: math.max(1, size.width - 1));

  static const drawnLines = StrutStyle(fontSize: 1, height: 1);

  double leadOf(int start) {
    final around = shape;
    if (around == null || start == 0) return 0;
    final index = around.blocks.indexAt(start);
    if (index < 0 || around.blocks.all[index].start != start) return 0;
    return around.gapBefore(index) * scaler.scale(style.fontSize!);
  }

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

class ChapterGeometry {
  ChapterGeometry._(this.layout);
  final PageLayout layout;
  final _parts = <ChapterPart>[];
  final _lines = <PageLine>[];
  bool get complete =>
      _parts.isNotEmpty && _parts.last.end == layout.source.length;
  double get bottom => _parts.lastOrNull?.bottom ?? 0;
  int get count => _parts.length;

  void extend() {
    final start = _parts.lastOrNull?.end ?? 0;
    final page = layout.page(start);
    final lead = layout.leadOf(start), base = bottom + lead;
    final height = layout.measureLines(start, page.end, _lines.add, base: base);
    _parts.add(ChapterPart(start, page.end, base, math.max(1.0, height), lead));
  }

  ChapterPart? part(int index) {
    if (index < 0) return null;
    while (_parts.length <= index && !complete) {
      extend();
    }
    return index < _parts.length ? _parts[index] : null;
  }

  int indexAt(int offset) {
    while (!complete && (_parts.isEmpty || _parts.last.end <= offset)) {
      extend();
    }
    return _parts
        .lastIndexWhere((v) => v.start <= offset)
        .clamp(0, _parts.length - 1);
  }

  PageLine? lineAt(int offset) {
    if (!complete && (_parts.isEmpty || _parts.last.end <= offset)) {
      indexAt(offset);
    }
    final index = _floor((v) => v.at <= offset) - 1;
    return index < 0 ? null : _lines[index];
  }

  double position(int offset) {
    final block = part(indexAt(offset))!;
    if (offset == block.start) return block.top;
    return lineAt(offset)?.top ?? block.top;
  }

  double passagePosition(int offset) {
    final line = position(offset);
    final space = layout.size.height * .2;
    if (line <= space) return 0;
    final index = _floor((v) => v.top < line - space);
    return index < _lines.length && _lines[index].top < line
        ? _lines[index].top
        : line - space;
  }

  int _floor(bool Function(PageLine) below) {
    int left = 0, right = _lines.length;
    while (left < right) {
      final i = (left + right) ~/ 2;
      if (below(_lines[i])) {
        left = i + 1;
      } else {
        right = i;
      }
    }
    return left;
  }

  ReadRange visible(double start, double height) {
    final end = start + height;
    while (!complete && bottom <= end) {
      extend();
    }
    final first = _floor((v) => v.top <= start + .5) - 1;
    final after = _floor((v) => v.top < end - .5);
    return (
      start: first < 0 ? 0 : _lines[first].at,
      end: after < _lines.length
          ? _lines[after].at
          : _parts.lastOrNull?.end ?? 0,
    );
  }
}

class ChapterPart {
  const ChapterPart(this.start, this.end, this.top, this.height, this.lead);
  final int start, end;
  final double top, height, lead;
  double get bottom => top + height;
}
