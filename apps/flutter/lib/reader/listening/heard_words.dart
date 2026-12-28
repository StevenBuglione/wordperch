import '../../domain/book_outline.dart' show chapterHeading, saidNumber;
import '../chapter_name.dart';
import '../devices/words.dart';
import '../i18n/language.dart';
import '../reading_time.dart';
import '../tv/two_places.dart' show placeAge;
import 'heard_book.dart';
import 'recorded_line.dart';

extension HeardWords on HeardBook {
  int _minutes(Duration time) =>
      (time.inSeconds / rate / 60).round().clamp(1, 99999);

  String? credit(ReaderStrings words) => [
    ?author,
    if (readBy case final reader?) words.listenReadBy(reader),
  ].join(' · ').nullIfEmpty;

  String? bookLeft(ReaderStrings words) => switch (leftInBook) {
    final left? => switch (spelledTime(words, _minutes(left))) {
      final time => words.readerPillBook(leadingCount(time), time),
    },
    null => null,
  };

  String? lengthOf(ReaderStrings words, HeardChapter chapter) =>
      switch (chapter.length) {
        final length? => spelledTime(words, _minutes(length)),
        null => null,
      };

  String facts(ReaderStrings words) => [
    ?author,
    if (readBy case final reader?) words.listenReadBy(reader),
    if (year case final year?) '$year',
    if (bookLength case final length?)
      words.listenLength(spelledTime(words, _minutes(length))),
  ].join('  ·  ');

  bool inPart(ReaderStrings words) => switch (chapterHere) {
    final at? when _has(at) =>
      namedChapter(words, saidNumber(chapters[at].name), chapters[at].name) ==
          null,
    _ => false,
  };

  int? get chapterMinutes => switch (timeAt()) {
    final time? => _minutes(time.left),
    null => null,
  };

  List<String> whereNow(ReaderStrings words) => [
    ?chapterIn(words) ?? bookLeft(words),
    if (chapterIn(words) != null)
      if (timeAt() case final time?)
        switch ((time.left.inSeconds / rate / 60).floor()) {
          < 1 => words.readerHoldAlmost,
          final minutes => words.readerHoldMinutesLeft(minutes, minutes),
        },
  ];

  bool _has(int chapter) => chapter >= 0 && chapter < chapters.length;

  String furtherOn(ReaderStrings words, HeardElsewhere there) {
    if (there.begun) return words.placeBegun;
    final who = deviceSaid(words, there.device) ?? words.tvPlaceAnother;
    final chapter = there.chapter, gone = there.gone;
    if (chapter != null && chapter != chapterHere && _has(chapter)) {
      final name = chapters[chapter].name;
      final said = chapterHeading(name ?? '')?.number ?? saidNumber(name);
      if (said != null) return words.tvPlaceInChapter(who, said);
    }
    return chapter == null && gone != null
        ? words.tvPlaceAtTime(who, spelledTime(words, _minutes(gone)))
        : words.tvPlaceFurtherOn(who);
  }

  List<String> furtherDetail(
    ReaderStrings words,
    HeardElsewhere there, {
    required DateTime now,
  }) => [
    if (there.chapter case final chapter? when _has(chapter))
      chapterNamed(words, chapter),
    if (there.at case final at?) placeAge(words, now.difference(at)),
  ];

  String? refused(ReaderStrings words) => switch (refusal) {
    HeardRefusal.protected => words.listenProtected,
    HeardRefusal.unreadable => words.listenUnreadable,
    HeardRefusal.format => unheardIn(words, format),
    null => null,
  };

  String? leftOutIn(ReaderStrings words) => switch (leftOut) {
    0 => null,
    1 => words.listenLeftOutOne,
    final many => words.listenLeftOut(many),
  };

  String chapterNamed(ReaderStrings words, int index) =>
      recordedName(words, chapters[index].name, index, chapters.length);
}

extension on String {
  String? get nullIfEmpty => isEmpty ? null : this;
}
