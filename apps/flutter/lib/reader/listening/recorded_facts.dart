import '../../data/api/models.g.dart';
import '../../data/plays_here.dart';
import '../../domain/recording.dart';
import '../chapter_name.dart' show recordedName;
import '../i18n/language.dart';
import 'heard_book.dart';

mixin RecordedFacts on HeardBook {
  AudiobookDetails get book;
  Recording get recording;
  RecordedPlace get here;

  Audiobook get audiobook => book.audiobook;

  @override
  String get id => audiobook.id;
  @override
  String get title => audiobook.title;
  @override
  String? get author =>
      audiobook.authors.isEmpty ? null : audiobook.authors.join(', ');
  @override
  String? get readBy => audiobook.narrator;
  @override
  String? get about => book.about;
  @override
  int? get year => book.year;
  @override
  String? chapterIn(ReaderStrings words) => switch (chapterHere) {
    final index? => recordedName(
      words,
      recording.chapters[index].title,
      index,
      recording.chapters.length,
    ),
    null => null,
  };

  @override
  HeardRefusal? get refusal => switch (audiobook.state) {
    AudiobookState.protected => HeardRefusal.protected,
    AudiobookState.unreadable => HeardRefusal.unreadable,
    _ when book.parts.isEmpty => HeardRefusal.unreadable,
    _ when !book.parts.any(partPlaysHere) => HeardRefusal.format,
    _ => null,
  };
  @override
  String? get format => formatOf(book.parts.first.mediaType);
  @override
  int get leftOut => book.leftOut;
  @override
  int get unheard => chaptersUnheard(book);
  @override
  bool playsChapter(int index) =>
      partPlaysHere(book.parts[recording.chapters[index].part]);

  static Duration? _time(int? length) =>
      length == null ? null : Duration(milliseconds: length);

  @override
  List<HeardChapter> get chapters => [
    for (final (i, chapter) in recording.chapters.indexed)
      (
        number: i + 1,
        name: chapter.title,
        length: _time(recording.lengthOf(i)),
      ),
  ];
  @override
  int? get chapterHere => recording.chapterAt(here);

  int? get chapterEnd => switch (chapterHere) {
    final index? => recording.endOf(index),
    null => null,
  };

  @override
  HeardTime? timeAt([double? share]) {
    final index = chapterHere, end = chapterEnd;
    if (index == null || end == null) return null;
    final start = recording.chapters[index].start, whole = end - start;
    final gone = share == null
        ? (here.at - start).clamp(0, whole)
        : (whole * share.clamp(0, 1)).round();
    return (
      share: gone / whole,
      gone: Duration(milliseconds: gone),
      left: Duration(milliseconds: whole - gone),
      whole: Duration(milliseconds: whole),
    );
  }

  @override
  Duration? get leftInBook => _time(recording.leftFrom(here));
  @override
  Duration? get bookLength => _time(recording.leftFrom(Recording.beginning));
}
