typedef ChapterTime = ({int? chapter, int? book});

/// Page reading estimates are independent of Focus and speech playback.
class ReadingPace {
  const ReadingPace([this.wpm = 250]);
  final int wpm;
  static const choices = [150, 200, 250, 300, 350, 400, 500];
  factory ReadingPace.from(String? value) {
    final n = int.tryParse(value ?? '');
    return ReadingPace(n != null && n >= 100 && n <= 1000 ? n : 250);
  }
  int? minutes(int? words, int? fallback, {double fraction = 0}) {
    final count = words != null && words > 0 ? words : (fallback ?? 0) * 250;
    if (count <= 0) return null;
    final time = (count / wpm * (1 - fraction.clamp(0, 1))).ceil();
    return time < 1 ? 1 : time;
  }

  int? section(Map<String, dynamic>? s, {double fraction = 0}) =>
      minutes(s?['words'] as int?, s?['minutes'] as int?, fraction: fraction);
  ChapterTime remaining(
    List<Map<String, dynamic>> chapters,
    String href,
    int offset,
  ) {
    final here = chapters.where((s) => s['href'] == href).firstOrNull;
    if (here == null) return (chapter: null, book: null);
    final length = here['length'] as int? ?? 0;
    final left = section(here, fraction: length < 1 ? 0 : offset / length);
    final rest = chapters
        .where((s) => (s['index'] as int) > (here['index'] as int))
        .fold(0, (sum, s) => sum + (section(s) ?? 0));
    return (
      chapter: left,
      book: left == null && rest == 0 ? null : (left ?? 0) + rest,
    );
  }
}
