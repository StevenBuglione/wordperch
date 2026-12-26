import '../domain/chapter_span.dart';
import '../domain/printed_chapters.dart';
import '../domain/text_anchor.dart';
import 'reading_session.dart';
import 'words_ahead.dart';

extension ChapterReading on ReadingSession {
  int get _place => focus && offset < text.length ? playback.position : offset;

  ChapterSpan get _span => ChapterSpan.letters(
    printed,
    printed?.at(section, _place),
    section,
    text.length,
  );

  bool get chapterGoesOn {
    final next = following;
    final begun = next == null ? null : printed?.at(next, 0)?.from.section;
    return begun != null && begun <= section;
  }

  double get chapterShare => _span.share(section, _place);

  SpanPlace placeAt(double share) {
    final span = _span;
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
    final end = printed?.at(section, _place)?.to;
    if (end == null) return playback.timeLeft(preview: preview);
    final at = preview == null
        ? (section: section, unit: _place)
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
