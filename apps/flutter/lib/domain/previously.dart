import 'dart:math' as math;

import 'catch_up.dart';

class RecapLine {
  const RecapLine({
    this.words = '',
    this.said = '',
    this.href = '',
    this.start = 0,
    this.end = 0,
    this.last = false,
  });
  final String words, said, href;
  final int start, end;
  final bool last;

  bool same(RecapLine other) =>
      said == other.said &&
      href == other.href &&
      start == other.start &&
      end == other.end;
}

abstract final class Previously {
  static const most = 5, moments = 4;

  static List<CatchUpItem> key(CatchUp story) {
    if (story.now case final now?) {
      final path = story.path;
      return [
        ...path.skip(math.max(0, path.length - 2)),
        now,
        ...story.open.take(1),
      ];
    }
    final marked = [...story.marked]
      ..sort((a, b) {
        final by = (a.chapter ?? 0).compareTo(b.chapter ?? 0);
        return by == 0 ? a.start.compareTo(b.start) : by;
      });
    return [for (final line in marked) CatchUpItem('', line)];
  }

  static List<RecapLine> arrange(
    List<RecapLine> shown,
    List<RecapLine> coming,
    List<RecapLine> last,
  ) {
    if (shown.any((line) => line.last)) return shown;
    final fresh = coming
        .where((line) => !shown.any(line.same))
        .take(math.max(0, moments - shown.length));
    final before = [...shown, ...fresh];
    final room = math.max(1, most - before.length);
    return [...before, ...last.skip(math.max(0, last.length - room))];
  }
}
