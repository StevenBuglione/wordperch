import 'package:material_ui/material_ui.dart';

import 'chapter_style.dart';

typedef _Change = ({int from, int to, int left, int right});

class ParagraphRun {
  const ParagraphRun._(this.span, this._changes);
  final TextSpan span;
  final List<_Change> _changes;
  bool get remapped => _changes.isNotEmpty;

  int sourceIndex(int shown) {
    var delta = 0;
    for (final c in _changes) {
      if (shown < c.left) break;
      if (shown == c.left && c.left < c.right) return c.from;
      if (shown < c.right) return c.to;
      delta = c.to - c.right;
    }
    return shown + delta;
  }

  int visualIndex(int source) {
    var delta = 0;
    for (final c in _changes) {
      if (source < c.from) break;
      if (source == c.from && c.from < c.to) return c.left;
      if (source < c.to) return c.right;
      delta = c.right - c.to;
    }
    return source + delta;
  }

  TextSpan emphasize(int start, int end, Color accent) {
    if (start >= end) return span;
    final first = visualIndex(start), last = visualIndex(end);
    var offset = 0;
    TextSpan mark(TextSpan part) {
      final value = part.text;
      if (value == null) {
        return TextSpan(
          style: part.style,
          children: part.children?.cast<TextSpan>().map(mark).toList(),
        );
      }
      final from = (first - offset).clamp(0, value.length);
      final to = (last - offset).clamp(0, value.length);
      offset += value.length;
      if (from >= to) return part;
      return TextSpan(
        style: part.style,
        children: [
          if (from > 0) TextSpan(text: value.substring(0, from)),
          TextSpan(
            text: value.substring(from, to),
            style: TextStyle(
              backgroundColor: accent.withValues(alpha: .23),
              decoration: TextDecoration.underline,
              decorationColor: accent,
              decorationThickness: 1.4,
            ),
          ),
          if (to < value.length) TextSpan(text: value.substring(to)),
        ],
      );
    }

    return mark(span);
  }

  static final _breaks = RegExp(r'\n\s*\n');

  factory ParagraphRun(
    String source,
    int start,
    int end,
    TextStyle base,
    ChapterStyle? markup, {
    TextStyle? titleStyle,
    required double? gap,
    required double indent,
    required bool dropCaps,
    required int opening,
    List<int> hyphens = const [],
  }) {
    TextSpan original(int from, int to) =>
        markup?.span(from, to, base, dropCaps, titleStyle: titleStyle) ??
        TextSpan(text: source.substring(from, to), style: base);
    if (gap == null && indent == 0 && hyphens.isEmpty || start >= end) {
      return ParagraphRun._(original(start, end), const []);
    }
    final pieces = <TextSpan>[];
    final changes = <_Change>[];
    final size = base.fontSize!;
    var cursor = start, shown = 0;
    void append(int to) {
      if (to <= cursor) return;
      pieces.add(original(cursor, to));
      shown += to - cursor;
      cursor = to;
    }

    void replace(int to, String text, TextStyle style) {
      if (text.length != to - cursor) {
        changes.add((
          from: cursor - start,
          to: to - start,
          left: shown,
          right: shown + text.length,
        ));
      }
      if (text.isNotEmpty) pieces.add(TextSpan(text: text, style: style));
      shown += text.length;
      cursor = to;
    }

    var next = 0;
    void keep(int to) {
      while (next < hyphens.length && hyphens[next] <= to) {
        final at = hyphens[next++];
        if (at <= cursor) continue;
        append(at);
        replace(at, '\u2010', base);
      }
      append(to);
    }

    void pad(int at) {
      if (indent == 0 || at >= end || at <= opening) return;
      if (markup?.styles.any(
            (m) =>
                (m.kind == 'heading' || m.kind == 'epigraph') &&
                m.start <= at &&
                m.end > at,
          ) ==
          true) {
        return;
      }
      replace(
        at,
        '\u2003',
        base.copyWith(
          fontSize: size * indent,
          height: .05,
          wordSpacing: 0,
          letterSpacing: 0,
        ),
      );
    }

    if (start > 0 && source.codeUnitAt(start - 1) == 10) {
      int i = start - 2;
      while (i >= 0 && source.codeUnitAt(i) != 10 && source[i].trim().isEmpty) {
        i--;
      }
      if (i >= 0 && source.codeUnitAt(i) == 10) pad(start);
    }
    final part = source.substring(start, end);
    for (final line in _breaks.allMatches(part)) {
      final before = start + line.start, after = start + line.end;
      if (gap != null) {
        keep(before + 1);
        replace(after, gap == 0 ? '' : '\n', base.copyWith(height: gap));
      } else {
        keep(after);
      }
      pad(after);
    }
    keep(end);
    if (pieces.length == 1 && changes.isEmpty) {
      return ParagraphRun._(pieces.single, const []);
    }
    return ParagraphRun._(TextSpan(style: base, children: pieces), changes);
  }
}
