import 'dart:math' as math;

import 'package:flutter/foundation.dart' show listEquals;
import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/notes.dart';
import '../domain/text_anchor.dart';
import 'i18n/language.dart';

typedef Figure = ({int at, String path, String alt});
typedef InlineNote = ({int start, int end, String body});

class ChapterStyle {
  static bool leans(Map<String, dynamic> mark) =>
      mark['kind'] == 'em' || mark['kind'] == 'epigraph';
  bool get leaning =>
      styles.any((mark) => mark.kind == 'em' || mark.kind == 'epigraph');
  ChapterStyle(
    this.source,
    List<Json> input, {
    List<Annotation> annotations = const [],
    String? href,
  }) {
    for (final mark in input) {
      final start = mark['start'], end = mark['end'];
      if (start is! int || end is! int || !validOffsets(source, start, end)) {
        continue;
      }
      if (mark['kind'] == 'figure') {
        if (mark['image'] case final String path when path.isNotEmpty) {
          figures.add((
            at: start,
            path: path,
            alt: mark['alt'] as String? ?? '',
          ));
        }
        continue;
      }
      if (start >= end) continue;
      if (mark['kind'] == 'note' && mark['note'] is String) {
        notes.add((start: start, end: end, body: mark['note'] as String));
      }
      styles.add((
        start: start,
        end: end,
        kind: mark['kind'] as String,
        level: mark['level'] as int? ?? 2,
      ));
    }
    styles.sort((a, b) => a.start.compareTo(b.start));
    figures.sort((a, b) => a.at.compareTo(b.at));
    int body = 0;
    for (final mark in styles.where(
      (m) => m.kind == 'heading' || m.kind == 'epigraph',
    )) {
      if (mark.start > body + 2) break;
      body = mark.end + 2;
    }
    firstBody = body;
    final stop = body < source.length ? source.indexOf('\n', body) : 0;
    if (input.isNotEmpty && (stop < 0 ? source.length : stop) - body > 120) {
      final letter = RegExp(
        r'\p{L}',
        unicode: true,
      ).firstMatch(source.substring(body, body + 4));
      if (letter != null && letter.start <= 2) {
        styles.add((
          start: body,
          end: body + letter.end,
          kind: 'drop',
          level: 0,
        ));
      }
    }
    for (final note in annotations) {
      if (note.href == href && note.anchoredHere && note.matches(source)) {
        _annotations.add(note);
        styles.add((
          start: note.start,
          end: note.end,
          kind: 'highlight',
          level: 0,
        ));
      }
    }
  }
  late final int firstBody;
  final String source;
  final _annotations = <Annotation>[];
  Annotation? exact(int start, int end) =>
      _annotations.where((n) => n.start == start && n.end == end).firstOrNull;
  Annotation? overlap(int start, int end) =>
      exact(start, end) ??
      _annotations.where((n) => n.start < end && n.end > start).firstOrNull;
  final figures = <Figure>[];
  final notes = <InlineNote>[];
  final styles = <({int start, int end, String kind, int level})>[];

  bool sameLayout(ChapterStyle other) =>
      source == other.source &&
      firstBody == other.firstBody &&
      listEquals(figures, other.figures) &&
      listEquals(
        styles.where((s) => s.kind != 'highlight').toList(),
        other.styles.where((s) => s.kind != 'highlight').toList(),
      );

  String? highlighted(int start, int end, {required bool full}) {
    final ranges = styles.where(
      (s) => s.kind == 'highlight' && s.start < end && s.end > start,
    );
    if (ranges.isEmpty) return null;
    if (!full) return shownWords.readerHighlighted;
    final words = ranges
        .map(
          (s) => source.substring(
            s.start.clamp(start, end),
            s.end.clamp(start, end),
          ),
        )
        .join(' … ');
    return shownWords.readerHighlightedWords(words);
  }

  TextSpan span(
    int start,
    int end,
    TextStyle base,
    bool dropCaps, {
    TextStyle? titleStyle,
    TextStyle Function(TextStyle body, int level)? heading,
  }) {
    final inside = styles
        .where(
          (s) =>
              s.start < end && s.end > start && (dropCaps || s.kind != 'drop'),
        )
        .toList();
    if (inside.isEmpty) {
      return TextSpan(text: source.substring(start, end), style: base);
    }
    final cuts = <int>{
      start,
      end,
      for (final s in inside) ...[
        math.max(start, s.start),
        math.min(end, s.end),
      ],
    }.toList()..sort();
    final pieces = <TextSpan>[];
    final size = base.fontSize!;
    for (int i = 0; i + 1 < cuts.length; i++) {
      final a = cuts[i], b = cuts[i + 1];
      var style = base;
      for (final mark in inside) {
        if (mark.end <= a || mark.start >= b) continue;
        style = switch (mark.kind) {
          'heading' when heading != null => heading(style, mark.level),
          'heading' when mark.level == 1 && titleStyle != null => style.merge(
            titleStyle,
          ),
          'heading' => style.copyWith(
            fontSize:
                size *
                switch (mark.level) {
                  1 => 1.45,
                  2 => 1.3,
                  3 => 1.18,
                  _ => 1.08,
                },
            fontWeight: FontWeight.w600,
            height: 1.2,
          ),
          'epigraph' => style.copyWith(
            fontSize: size * .92,
            fontStyle: FontStyle.italic,
            color: base.color?.withValues(alpha: .82),
          ),
          'strong' => style.copyWith(fontWeight: FontWeight.w600),
          'em' => style.copyWith(fontStyle: FontStyle.italic),
          'drop' => style.copyWith(
            fontSize: size * 2.3,
            fontWeight: FontWeight.w500,
            height: 1.04,
          ),
          'note' => style.copyWith(
            fontSize: size * .72,
            fontWeight: FontWeight.w600,
            decoration: TextDecoration.underline,
            color: base.color?.withValues(alpha: .8),
          ),
          'highlight' => style.copyWith(
            backgroundColor: const Color(0x55ffcf3f),
          ),
          _ => style,
        };
      }
      pieces.add(TextSpan(text: source.substring(a, b), style: style));
    }
    return TextSpan(style: base, children: pieces);
  }
}
