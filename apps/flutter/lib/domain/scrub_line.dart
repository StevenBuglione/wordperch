import 'dart:math' as math;

class ScrubLine {
  const ScrubLine({
    required this.length,
    required this.pages,
    required this.chapters,
    this.grip = 14,
  });
  final double length, grip;
  final int pages;
  final List<int> chapters;

  static const _apart = 5.0;

  double get _room => math.max(1, length - grip);

  double centerOf(int page) =>
      grip / 2 +
      (pages < 2 ? 0 : (page - 1).clamp(0, pages - 1) / (pages - 1)) * _room;

  int pageAt(double center) {
    final share = ((center - grip / 2) / _room).clamp(0.0, 1.0);
    return 1 + (share * math.max(0, pages - 1)).round();
  }

  int chapterOf(int page) =>
      math.max(0, chapters.lastIndexWhere((first) => first <= page));

  List<double> ticks() {
    final result = <double>[];
    for (final first in chapters.skip(1)) {
      final at = centerOf(first);
      if (result.isEmpty || at - result.last >= _apart) result.add(at);
    }
    return result;
  }
}
