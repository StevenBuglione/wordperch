import '../../domain/chapter_span.dart';
import '../../domain/narration.dart';
import '../../domain/reading_pace.dart';
import '../chapter_name.dart';
import '../i18n/language.dart';
import '../music/reading_music.dart';
import '../reading_session.dart';
import 'heard_book.dart';

mixin SpokenBook on HeardBook {
  ReadingSession get r;
  NarrationTrack get track;

  static const wordsAMinute = ReadingPace.voice;

  @override
  String get id => r.book?.id ?? '';
  @override
  String get title => r.book?.title ?? '';
  @override
  String? get author => r.book?.author;
  @override
  String? chapterIn(ReaderStrings words) => chapterLine(words, r);
  @override
  String? shortIn(ReaderStrings words) => chapterShort(words, r);
  @override
  ReadingMusic? get music => r.music;
  @override
  Future<bool> save() => r.save();

  @override
  HeardMoves get moves => HeardMoves.sentences;
  @override
  Object get stretch => track;
  @override
  Object get moment => (r.section, track.sentence(r.offset));

  ChapterSpan get span => ChapterSpan.words(
    r.printed,
    r.printed?.at(r.section, r.offset),
    r.section,
    track.words.length,
    word: track.word,
  );
  int get wordsHeard => span.done(r.section, track.word(r.offset));
  double get position => span.share(r.section, track.word(r.offset));
  double get chapterMinutes =>
      (span.total - wordsHeard) / (wordsAMinute * rate);
  int get minutesLeft => ReadingPace.told(chapterMinutes);

  static Duration _time(int words) => Duration(
    microseconds: (words * Duration.microsecondsPerMinute / wordsAMinute)
        .round(),
  );

  @override
  HeardTime timeAt([double? share]) {
    final span = this.span, total = span.total;
    final word = track.word(r.offset);
    final gone = share == null
        ? span.done(r.section, word)
        : (total * share).floor();
    return (
      share: share ?? span.share(r.section, word),
      gone: _time(gone),
      left: _time(total - gone),
      whole: _time(total),
    );
  }

  @override
  void jump(double seconds) {
    final total = span.total;
    if (total == 0) return;
    seek((position + seconds * wordsAMinute * rate / (60 * total)).clamp(0, 1));
  }
}
