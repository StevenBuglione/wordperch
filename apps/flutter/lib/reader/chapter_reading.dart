import '../domain/chapter_span.dart';
import '../domain/printed_chapters.dart';
import '../domain/text_anchor.dart';
import 'chapter_name.dart';
import 'reading_session.dart';
import 'words_ahead.dart';

extension ChapterReading on ReadingSession {
  int get reachedAt =>
      focus && offset < text.length ? playback.position : offset;

  ChapterSpan get chapterSpan => ChapterSpan.letters(
    printed,
    printed?.at(section, reachedAt),
    section,
    text.length,
  );

  int? get chapterEnded => printed == null
      ? chapterHeard(this, (section, reachedAt))
      : chapterGoesOn
      ? null
      : printed!.at(section, text.length - 1)?.number;

  int get nextFile => following ?? section + 1;

  BookPoint get nextChapter => switch (printed?.at(section, reachedAt)?.to) {
    final to? when to.section == section => to,
    _ => (section: nextFile, offset: 0),
  };

  int? chapterEndAfter(int offset) =>
      switch (printed?.at(section, offset)?.to) {
        (section: final at, offset: final end) when at == section => end,
        _ => null,
      };

  bool get chapterGoesOn => printed?.runsInto(nextFile) ?? false;

  double get chapterShare => chapterSpan.share(section, reachedAt);

  SpanPlace placeAt(double share) {
    final span = chapterSpan;
    return span.place((share * span.total).round());
  }

  String wordNear(double share) => switch (placeAt(share)) {
    (section: final at, :final unit) when at == section => playback.wordNear(
      unit,
    ),
    _ => '',
  };

  String contextNear(double share) => switch (placeAt(share)) {
    (section: final at, :final unit) when at == section => playback.contextAt(
      unit,
    ),
    _ => '',
  };

  Future<void> goToShare(double share) async {
    final to = placeAt(share);
    if (to.section != section) {
      await load(to.section, 0);
      if (section != to.section) return;
    }
    var at = to.unit.clamp(0, text.length);
    if (!validOffsets(text, at, at) && at > 0) at--;
    seek(at);
  }

  Duration focusLeft({double? preview}) {
    final end = printed?.at(section, reachedAt)?.to;
    if (end == null) return playback.timeLeft(preview: preview);
    final at = preview == null
        ? (section: section, unit: reachedAt)
        : placeAt(preview);
    if (at.section != section) {
      return _reading((section: at.section, offset: at.unit), end);
    }
    final rest = preview == null
        ? playback.timeLeft()
        : playback.timeFrom(at.unit);
    return end.section == section
        ? rest - playback.timeFrom(end.offset)
        : rest + _reading((section: section + 1, offset: 0), end);
  }

  Duration _reading(BookPoint from, BookPoint to) => Duration(
    milliseconds: printed!.between(from, to).words * 60000 ~/ playback.pace,
  );
}
