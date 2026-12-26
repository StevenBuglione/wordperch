import 'dart:math' as math;

import 'printed_chapters.dart';

typedef ChapterTime = ({int? chapter, int? book});

class ReadingPace {
  const ReadingPace([this.wpm = 250]);
  ReadingPace.aloud([double rate = 1]) : wpm = (voice * rate).round();
  final int wpm;
  static const voice = 170;
  static const choices = [150, 200, 250, 300, 350, 400, 500];
  factory ReadingPace.from(String? value) {
    final n = int.tryParse(value ?? '');
    return ReadingPace(n != null && n >= 100 && n <= 1000 ? n : 250);
  }
  int? minutes(int? words, int? fallback, {double fraction = 0}) {
    final count = _count(words, fallback);
    return count <= 0 ? null : _time(count * (1 - fraction.clamp(0, 1)));
  }

  static int told(double minutes) => math.max(1, minutes.round());
  static int _count(int? words, int? fallback) =>
      words != null && words > 0 ? words : (fallback ?? 0) * 250;
  int _time(num words) => told(words / wpm);

  int? section(Map<String, dynamic>? s, {double fraction = 0}) =>
      switch (s?['heard']) {
        final int whole => (whole * (1 - fraction)).round(),
        _ => minutes(
          s?['words'] as int?,
          s?['minutes'] as int?,
          fraction: fraction,
        ),
      };
  ChapterTime remaining(
    List<Map<String, dynamic>> chapters,
    String href,
    int offset, [
    PrintedChapters? printed,
  ]) {
    if (printed?.leftFrom(href, offset) case (:final chapter, :final after)) {
      return _left(
        _count(chapter.words, chapter.minutes),
        _count(after.words, after.minutes),
      );
    }
    final here = chapters.where((s) => s['href'] == href).firstOrNull;
    if (here == null) return (chapter: null, book: null);
    final length = here['length'] as int? ?? 0;
    final count = _count(here['words'] as int?, here['minutes'] as int?);
    return _left(
      length < 1 ? count : count * (1 - (offset / length).clamp(0, 1)),
      chapters
          .where((s) => (s['index'] as int) > (here['index'] as int))
          .fold(
            0,
            (sum, s) => sum + _count(s['words'] as int?, s['minutes'] as int?),
          ),
      known: count > 0,
    );
  }

  ChapterTime _left(num chapter, num after, {bool? known}) {
    final here = known ?? chapter > 0;
    return (
      chapter: here ? _time(chapter) : null,
      book: here || after > 0 ? _time(chapter + after) : null,
    );
  }
}
