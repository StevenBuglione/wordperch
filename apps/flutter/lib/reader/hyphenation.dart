import 'dart:math' as math;
import 'package:flutter/foundation.dart';
import 'package:flutter/painting.dart';
import 'package:flutter/services.dart';
import 'chapter_style.dart';
import 'paragraph_run.dart';

bool get androidHyphenation =>
    !kIsWeb && defaultTargetPlatform == TargetPlatform.android;

const _channel = MethodChannel('wordperch/paragraph');
final _letter = RegExp(r'\p{L}', unicode: true);

/// Only the system dictionary proposes breaks. Absence of a dictionary (or a
/// detached Android engine) leaves the ordinary wrapping algorithm intact.
Future<List<int>> paragraphBreaks(
  String text,
  TextStyle style,
  TextScaler scaler,
  double width,
  ChapterStyle? marks, {
  required bool Function() current,
}) async {
  final result = <int>[];
  final size = style.fontSize!;
  final scaled = scaler.scale(size);
  final excluded = marks?.styles
      .where((m) => m.kind == 'epigraph' || m.kind == 'heading')
      .toList();
  try {
    for (int start = 0; start < text.length && current();) {
      int end = math.min(text.length, start + 32768);
      if (end < text.length) {
        final newline = text.lastIndexOf('\n', end - 1);
        if (newline > start + 16384) {
          end = newline + 1;
        } else if ((text.codeUnitAt(end) & 0xfc00) == 0xdc00) {
          end--;
        }
      }
      final points = await _channel.invokeListMethod<int>('breaks', {
        'text': text.substring(start, end),
        'width': width,
        'size': scaled,
        'letterSpacing': (style.letterSpacing ?? 0) / scaled,
        'wordSpacing': style.wordSpacing ?? 0.0,
        'family': style.fontFamily,
        'bold': (style.fontWeight?.value ?? 400) >= 600,
      });
      if (!current()) return const [];
      for (final p in points ?? const <int>[]) {
        final at = start + p;
        if (at <= start ||
            at >= end ||
            result.isNotEmpty && result.last >= at ||
            !_letter.hasMatch(text[at - 1]) ||
            !_letter.hasMatch(text[at])) {
          continue;
        }
        if (excluded?.any((m) => m.start <= at && m.end >= at) == true) {
          continue;
        }
        result.add(at);
      }
      start = end;
    }
  } on PlatformException {
    return const [];
  } on MissingPluginException {
    return const [];
  }
  return result;
}

/// Android and Flutter can shape a run differently, particularly with imported
/// fonts and inline styles. Never leave a dictionary hyphen inside a line.
ParagraphRun wrapWithBreaks(
  int start,
  List<int> points,
  ParagraphRun Function(List<int>) compose,
  TextPainter Function(ParagraphRun) paint,
  double width,
) {
  var candidates = points;
  // Removing a break can move a later one. Bound the cost for very long runs.
  for (int pass = 0; pass < 3 && candidates.isNotEmpty; pass++) {
    final run = compose(candidates);
    final painter = paint(run);
    try {
      final accepted = <int>[];
      bool canBreak(int at) {
        final after = run.visualIndex(at - start);
        final line = painter.getLineBoundary(TextPosition(offset: after - 1));
        return line.end == after && line.start < after - 1;
      }

      accepted.addAll(candidates.where(canBreak));
      // Page measurement keeps a one-pixel guard. Verify actual paint width too.
      painter.layout(maxWidth: width);
      accepted.removeWhere((point) => !canBreak(point));
      if (accepted.length == candidates.length) return run;
      candidates = accepted;
    } finally {
      painter.dispose();
    }
  }
  return compose(const []);
}
