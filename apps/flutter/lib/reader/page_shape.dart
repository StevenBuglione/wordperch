import 'dart:math' as math;

import 'package:collection/collection.dart';
import 'package:material_ui/material_ui.dart';

import '../domain/hyphen_rules.dart';
import '../domain/text_blocks.dart';
import '../domain/writing_direction.dart';
import 'chapter_style.dart';
import 'paragraph_run.dart';

typedef PageSpacing = ({
  double gap,
  double indent,
  bool dropCaps,
  bool hyphens,
  bool justify,
});

TextStyle pageHeadingStyle(TextStyle body, int level) => body.copyWith(
  fontSize: body.fontSize! * (level <= 1 ? 1.4 : 1.1),
  fontWeight: FontWeight.w700,
  fontVariations: [
    for (final axis in body.fontVariations ?? const <FontVariation>[])
      if (axis.axis != 'wght') axis,
    const FontVariation.weight(680),
  ],
  letterSpacing: 0,
  height: 1.24,
);

class PageShape {
  PageShape({
    required String source,
    required this.style,
    required this.scaler,
    required this.width,
    required this.spacing,
    this.markup,
    this.language,
  }) : blocks = TextBlocks(source, markup?.styles ?? const []),
       _rules = spacing.hyphens && language != null
           ? HyphenRules(language)
           : null;

  final TextBlocks blocks;
  late final direction = WritingDirection.rightToLeft(blocks.source)
      ? TextDirection.rtl
      : TextDirection.ltr;
  final TextStyle style;
  final TextScaler scaler;
  final double width;
  final PageSpacing spacing;
  final HyphenLanguage? language;
  ChapterStyle? markup;
  final HyphenRules? _rules;
  final _leads = <int, List<(int, double)>>{};
  final _hyphens = <int, List<int>>{};

  PageShape like(String source, ChapterStyle? markup) => PageShape(
    source: source,
    style: style,
    scaler: scaler,
    width: width,
    spacing: spacing,
    markup: markup,
    language: language,
  );

  String get source => blocks.source;

  TextSpan original(int from, int to) =>
      markup?.span(
        from,
        to,
        style,
        spacing.dropCaps,
        heading: pageHeadingStyle,
      ) ??
      TextSpan(text: source.substring(from, to), style: style);

  late final double _blank = () {
    final big = style.copyWith(fontSize: 100, letterSpacing: 0, wordSpacing: 0);
    double wide(String text) {
      final painter = TextPainter(
        text: TextSpan(text: text, style: big),
        textDirection: direction,
      )..layout();
      final width = painter.width;
      painter.dispose();
      return width;
    }

    return math.max(.05, (wide('n\u00a0n') - wide('nn')) / 100);
  }();

  TextStyle spacer(double room) {
    final wanted = room / _blank;
    var size = wanted;
    for (var i = 0; i < 4; i++) {
      size *= wanted / scaler.scale(size);
    }
    return style.copyWith(
      fontSize: size,
      height: 1 / size,
      leadingDistribution: TextLeadingDistribution.proportional,
      letterSpacing: 0,
      wordSpacing: 0,
    );
  }

  double gapBefore(int index) {
    if (index == 0) return 0;
    double around(TextBlock block, {required bool above}) =>
        switch (block.kind) {
          BlockKind.heading when block.level <= 1 => above ? 1.2 : .9,
          BlockKind.heading => above ? .55 : .24,
          BlockKind.epigraph => .9,
          BlockKind.ornament => .7,
          BlockKind.line => .6,
          BlockKind.prose => spacing.gap,
        };
    final before = blocks.all[index - 1], here = blocks.all[index];
    if (before.kind == here.kind) {
      return switch (here.kind) {
        BlockKind.prose => spacing.gap,
        BlockKind.epigraph => .3,
        BlockKind.heading => .3,
        _ => 0,
      };
    }
    return math.max(around(before, above: false), around(here, above: true));
  }

  List<(int, double)> leads(int index) {
    final block = blocks.all[index];
    if (block.kind == BlockKind.prose) {
      return blocks.opensSection(index) || spacing.indent == 0
          ? const []
          : [(block.start, scaler.scale(style.fontSize!) * spacing.indent)];
    }
    return block.centered
        ? _leads[index] ??= _centered(block)
        : const <(int, double)>[];
  }

  List<(int, double)> _centered(TextBlock block) {
    final painter = _paint(original(block.start, block.end));
    try {
      final result = <(int, double)>[];
      var at = 0;
      for (final line in painter.computeLineMetrics()) {
        final room = (width - line.width) / 2 - .5;
        if (room > 1) result.add((block.start + at, room));
        at = painter.getLineBoundary(TextPosition(offset: at)).end;
        while (block.start + at < block.end &&
            source.codeUnitAt(block.start + at) == 32) {
          at++;
        }
      }
      return result;
    } finally {
      painter.dispose();
    }
  }

  TextPainter _paint(TextSpan span) =>
      TextPainter(text: span, textDirection: direction, textScaler: scaler)
        ..layout(maxWidth: width);

  List<int> hyphens(int start, int end) {
    if (_rules == null || start >= end) return const [];
    final result = <int>[];
    var index = math.max(0, blocks.indexAt(start));
    for (; index < blocks.all.length; index++) {
      final block = blocks.all[index];
      if (block.start >= end) break;
      if (block.kind != BlockKind.prose) continue;
      final found = _hyphens[index] ??= _breaks(block);
      result.addAll(found.sublist(lowerBound(found, start + 1)));
    }
    return result.where((at) => at <= end).toList();
  }

  List<int> _breaks(TextBlock block) {
    final accepted = <int>[];
    final spare = scaler.scale(style.fontSize!) * (spacing.justify ? .8 : 1.7);
    var line = 0;
    while (true) {
      final run = ParagraphRun.shaped(
        this,
        block.start,
        block.end,
        hyphens: accepted,
      );
      final painter = _paint(run.span);
      try {
        final next = _nextBreak(block, run, painter, line, spare, accepted);
        if (next == null) return accepted;
        accepted.add(next.$1);
        line = next.$2;
      } finally {
        painter.dispose();
      }
    }
  }

  (int, int)? _nextBreak(
    TextBlock block,
    ParagraphRun run,
    TextPainter painter,
    int from,
    double spare,
    List<int> accepted,
  ) {
    final lines = painter.computeLineMetrics();
    for (var i = from; i + 1 < lines.length; i++) {
      final room = width - lines[i].left - lines[i].width;
      if (room < spare) continue;
      final below = painter.getPositionForOffset(
        Offset(0, lines[i + 1].baseline - 1),
      );
      final shown = painter.getLineBoundary(below).start;
      final word = _wordAt(block.start + run.sourceIndex(shown), block.end);
      if (word == null || _stacked(painter, run, block, lines, i, accepted)) {
        continue;
      }
      final points = _rules!.points(source.substring(word.$1, word.$2));
      for (final point in points.reversed) {
        if (_width(word.$1, word.$1 + point) <= room - .5) {
          return (word.$1 + point, i + 1);
        }
      }
    }
    return null;
  }

  bool _stacked(
    TextPainter painter,
    ParagraphRun run,
    TextBlock block,
    List<LineMetrics> lines,
    int line,
    List<int> accepted,
  ) {
    if (line < 2) return false;
    bool broken(int i) {
      final place = painter.getPositionForOffset(
        Offset(0, lines[i].baseline - 1),
      );
      final start = painter.getLineBoundary(place).start;
      return accepted.contains(block.start + run.sourceIndex(start));
    }

    return broken(line) && broken(line - 1);
  }

  static final _wordHere = RegExp(r'[“‘"(\[]*(\p{L}+)', unicode: true);

  (int, int)? _wordAt(int at, int end) {
    final match = _wordHere.matchAsPrefix(source, at);
    if (match == null || match.end > end) return null;
    if (match.end < end && "’'-‐".contains(source[match.end])) return null;
    return (match.end - match[1]!.length, match.end);
  }

  final _widths = <String, double>{};
  double _width(int from, int to) =>
      _widths['${source.substring(from, to)}\u2010'] ??= () {
        final painter = _paint(
          TextSpan(text: ' ${source.substring(from, to)}\u2010', style: style),
        );
        final width = painter.width;
        painter.dispose();
        return width;
      }();
}
