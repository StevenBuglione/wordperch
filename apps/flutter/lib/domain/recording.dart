import 'dart:math' as math;

typedef RecordedPlace = ({int part, int at});
typedef RecordedChapter = ({String? title, int part, int start, int? end});

class Recording {
  Recording(List<int?> lengths, this.chapters) : lengths = [...lengths];
  final List<int?> lengths;
  final List<RecordedChapter> chapters;

  static const beginning = (part: 0, at: 0);
  static const apart = 30000;
  static const _brink = 500;

  bool learn(int part, int length) {
    if (length <= 0 || lengths[part] != null) return false;
    lengths[part] = length;
    return true;
  }

  int? chapterAt(RecordedPlace place) {
    int? found;
    for (final (i, chapter) in chapters.indexed) {
      if (chapter.part != place.part) continue;
      if (found == null || chapter.start <= place.at) found = i;
    }
    return found;
  }

  int? lastIn(int part) {
    final found = chapters.lastIndexWhere((chapter) => chapter.part == part);
    return found < 0 ? null : found;
  }

  int? endOf(int index) {
    final chapter = chapters[index];
    final next = chapters.elementAtOrNull(index + 1);
    final end =
        chapter.end ??
        (next?.part == chapter.part ? next!.start : lengths[chapter.part]);
    return end == null || end <= chapter.start ? null : end;
  }

  int? lengthOf(int index) => switch (endOf(index)) {
    final end? => end - chapters[index].start,
    null => null,
  };

  RecordedPlace? within(int index, double share) {
    final end = endOf(index);
    if (end == null) return null;
    final start = chapters[index].start;
    final at = start + ((end - start) * share.clamp(0, 1)).round();
    return (
      part: chapters[index].part,
      at: math.min(at, math.max(start, end - _brink)),
    );
  }

  RecordedPlace moved(RecordedPlace from, int by) {
    var part = from.part, at = from.at + by;
    while (at < 0 && part > 0) {
      final before = lengths[part - 1];
      if (before == null) break;
      part--;
      at += before;
    }
    while (at >= (lengths[part] ?? at + 1)) {
      final length = lengths[part]!;
      if (part + 1 == lengths.length) return (part: part, at: length);
      part++;
      at -= length;
    }
    return (part: part, at: math.max(0, at));
  }

  int? leftFrom(RecordedPlace place) {
    var left = -place.at;
    for (final length in lengths.skip(place.part)) {
      if (length == null) return null;
      left += length;
    }
    return math.max(0, left);
  }

  RecordedPlace fitted(RecordedPlace place) =>
      place.part < 0 || place.part >= lengths.length
      ? beginning
      : (
          part: place.part,
          at: place.at.clamp(0, lengths[place.part] ?? place.at),
        );

  static bool beyond(RecordedPlace there, RecordedPlace here) =>
      there.part > here.part ||
      there.part == here.part && there.at > here.at + apart;
}
