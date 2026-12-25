import 'catch_up.dart';

enum TestKind { order, voice, place, words }

class TestChoice {
  const TestChoice(this.id, this.text, {this.chapter});
  final String id, text;
  final int? chapter;
}

class TestQuestion {
  const TestQuestion({
    required this.id,
    required this.kind,
    required this.from,
    this.choices = const [],
    this.answer = const [],
    this.lit = (0, 0),
    this.ask = '',
    this.about,
    this.judged = false,
  });
  final String id, ask;
  final TestKind kind;
  final BookLine from;
  final List<TestChoice> choices;
  final List<String> answer;
  final (int, int) lit;
  final int? about;
  final bool judged;

  String get line => from.words.substring(lit.$1, lit.$2);

  TestChoice choice(String id) => choices.firstWhere((one) => one.id == id);

  bool get whole => switch (kind) {
    TestKind.voice =>
      _litFits && choices.length > 1 && answer.length == 1 && _known,
    TestKind.place => _litFits && from.chapter != null,
    TestKind.order =>
      choices.length > 2 && answer.toSet().length == choices.length && _known,
    TestKind.words => ask.isNotEmpty || about != null,
  };

  bool get _litFits =>
      lit.$1 >= 0 && lit.$1 < lit.$2 && lit.$2 <= from.words.length;
  bool get _known =>
      answer.every((id) => choices.any((choice) => choice.id == id));
}

class TestRound {
  const TestRound._(this.id, this.questions, this.chapters);
  final String id;
  final List<TestQuestion> questions;
  final List<NamedChapter> chapters;

  static const _least = 2, _placeNeeds = 3;

  static TestRound? of(
    String id,
    List<TestQuestion> questions,
    List<NamedChapter> chapters,
  ) {
    final asked = [
      for (final question in questions)
        if (question.whole)
          if (question.kind != TestKind.place ||
              chapters.length >= _placeNeeds &&
                  chapters.any((one) => one.number == question.from.chapter))
            question,
    ];
    return asked.length < _least ? null : TestRound._(id, asked, chapters);
  }
}

enum JudgedState { making, ready, none }

class TestJudged {
  const TestJudged(this.state, {this.covered = const [], this.left = const []});
  final JudgedState state;
  final List<CatchUpItem> covered, left;
}

class TestAnswer {
  const TestAnswer.voice(String id) : this._(id, null, const []);
  const TestAnswer.place(int chapter) : this._(null, chapter, const []);
  const TestAnswer.order(List<String> placed) : this._(null, null, placed);
  const TestAnswer._(this.voice, this.chapter, this.placed);
  final String? voice;
  final int? chapter;
  final List<String> placed;

  bool rightFor(TestQuestion question) => switch (question.kind) {
    TestKind.voice => question.answer.first == voice,
    TestKind.place => question.from.chapter == chapter,
    TestKind.order => question.answer.indexed.every(
      (one) => one.$1 < placed.length && placed[one.$1] == one.$2,
    ),
    TestKind.words => true,
  };
}

CatchUpItem? worthAnotherLook(TestQuestion question) => switch (question.kind) {
  TestKind.voice || TestKind.place => CatchUpItem(question.line, question.from),
  TestKind.order => switch (question.choices
      .where((one) => one.chapter == question.from.chapter)
      .firstOrNull) {
    final event? => CatchUpItem(event.text, question.from),
    null => null,
  },
  TestKind.words => null,
};
