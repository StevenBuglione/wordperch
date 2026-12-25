import '../../domain/catch_up.dart';
import '../../domain/test_me.dart';
import '../chapter_name.dart';
import '../i18n/language.dart';
import 'run.dart';

class TestWords {
  const TestWords(this.words);
  final ReaderStrings words;

  String ask(TestQuestion question) => switch (question.kind) {
    TestKind.voice => words.testMeWho,
    TestKind.place => words.testMeWhere,
    TestKind.order => words.testMeFirst,
    TestKind.words =>
      question.ask.isNotEmpty
          ? question.ask
          : words.testMeTell(question.about!),
  };

  String line(TestQuestion question) => quoted(question.line);

  String quoted(String line) =>
      RegExp('^[“"«‘]').hasMatch(line) ? line : words.testMeLine(line);

  String verdict(TestTurn turn) =>
      turn.right ? words.testMeRight : words.testMeWrong;

  String said(TestTurn turn) {
    final given = turn.given;
    if (given == null || turn.right) return '';
    return switch (turn.question.kind) {
      TestKind.voice => words.testMeYouSaid(
        turn.question.choice(given.voice!).text,
      ),
      TestKind.place => words.testMeYouSaid(
        words.libraryChapter(given.chapter!),
      ),
      _ => '',
    };
  }

  String put(int at) => [
    words.testMePutFirst,
    words.testMePutSecond,
    words.testMePutThird,
    words.testMePutFourth,
  ][at.clamp(0, 3)];

  String? chapter(NamedChapter chapter) =>
      namedChapter(words, chapter.number, chapter.title);

  String? titled(NamedChapter chapter) {
    final whole = this.chapter(chapter);
    return whole == words.libraryChapter(chapter.number) ? null : chapter.title;
  }

  String? where(TestRound round, BookLine from) {
    final number = from.chapter;
    if (number == null) return null;
    final known = round.chapters
        .where((one) => one.number == number)
        .firstOrNull;
    return known == null ? words.libraryChapter(number) : chapter(known);
  }
}
