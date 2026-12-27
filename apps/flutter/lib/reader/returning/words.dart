import '../../domain/catch_up.dart';
import '../../domain/catch_up_words.dart';
import '../../domain/returning.dart';
import '../i18n/language.dart';

class ReturnWords implements CatchUpWords {
  const ReturnWords(this.words);
  final ReaderStrings words;

  @override
  String chapter(int number) => words.libraryChapter(number);
  @override
  String get open => words.catchUpOpen;
  @override
  String get present => words.catchUpPresent;
  @override
  String get ideas => words.catchUpIdeas;
  @override
  String get path => words.catchUpPath;
  @override
  String get lastRead => words.catchUpLastRead;
  @override
  String get marked => words.catchUpMarked;
  @override
  String get noted => words.catchUpNoted;
  @override
  String get behind => words.catchUpBehind;
  @override
  String get talk => words.catchUpTalk;
  @override
  String get test => words.testMe;
  @override
  String get leaf => words.catchUpLeaf;
  @override
  String get people => words.remotePeopleSoFar;
  @override
  String get ask => words.catchUpAsk;
  @override
  String get asking => words.catchUpAsking;
  @override
  String get failed => words.catchUpFailed;

  String ago(Duration away) {
    final (:unit, :count) = awayFor(away);
    if (away.inDays == 1) return words.agoYesterday;
    return switch (unit) {
      AwayUnit.days => words.catchUpDaysAgo[count - 2],
      AwayUnit.weeks => words.catchUpWeeksAgo[count - 2],
      AwayUnit.months => words.catchUpMonthsAgo[count - 2],
      AwayUnit.years => words.catchUpYearAgo,
    };
  }

  String heading(String? chapter, Duration away) =>
      [?chapter, if (away.inDays >= 1) ago(away)].join(' · ');

  String about(BookReturn found, {required bool told}) {
    final story = found.story;
    if (told && story.written && story.short.isNotEmpty) return story.short;
    return switch (found.answer) {
      CatchUpAnswer.none || CatchUpAnswer.failed =>
        story.marked.isEmpty
            ? words.catchUpAboutLines
            : words.catchUpAboutPlain,
      _ when story.ideas => words.catchUpAboutIdeas,
      _ => words.catchUpAbout,
    };
  }
}
