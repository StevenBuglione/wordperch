import '../../domain/thinking.dart';
import '../i18n/language.dart';

typedef _Phrase = String Function(ReaderStrings words, RegExpMatch found);

final _phrases = <(RegExp, _Phrase)>[
  (RegExp(r'^Reading chapter (\S+)$'), (w, m) => w.liveReading(m[1])),
  (RegExp(r'^Read chapter (\S+)$'), (w, m) => w.thinkingReadChapter(m[1])),
  (RegExp(r'^Reading a chapter$'), (w, _) => w.thinkingAChapterDoing),
  (RegExp(r'^Read a chapter$'), (w, _) => w.thinkingAChapterDone),
  (
    RegExp(r'^Searching the book for “(.+)”$'),
    (w, m) => w.thinkingSearchForDoing(m[1]),
  ),
  (
    RegExp(r'^Searched the book for “(.+)”$'),
    (w, m) => w.thinkingSearchForDone(m[1]),
  ),
  (RegExp(r'^Searching the book$'), (w, _) => w.thinkingSearchDoing),
  (RegExp(r'^Searched the book$'), (w, _) => w.thinkingSearchDone),
  (RegExp(r'^Looking at the chapters$'), (w, _) => w.thinkingChaptersDoing),
  (RegExp(r'^Looked at the chapters$'), (w, _) => w.thinkingChaptersDone),
  (RegExp(r'^Going over the book so far$'), (w, _) => w.thinkingRecapDoing),
  (RegExp(r'^Went over the book so far$'), (w, _) => w.thinkingRecapDone),
  (
    RegExp(r'^Going over chapters (\S+) to (\S+)$'),
    (w, m) => w.thinkingRecapSomeDoing(m[1], m[2]),
  ),
  (
    RegExp(r'^Went over chapters (\S+) to (\S+)$'),
    (w, m) => w.thinkingRecapSomeDone(m[1], m[2]),
  ),
  (
    RegExp(r'^Going over chapter (\S+)$'),
    (w, m) => w.thinkingRecapOneDoing(m[1]),
  ),
  (
    RegExp(r'^Went over chapter (\S+)$'),
    (w, m) => w.thinkingRecapOneDone(m[1]),
  ),
  (
    RegExp(r'^Going over the book from chapter (\S+)$'),
    (w, m) => w.thinkingRecapFromDoing(m[1]),
  ),
  (
    RegExp(r'^Went over the book from chapter (\S+)$'),
    (w, m) => w.thinkingRecapFromDone(m[1]),
  ),
  (
    RegExp(r'^Going over the book up to chapter (\S+)$'),
    (w, m) => w.thinkingRecapToDoing(m[1]),
  ),
  (
    RegExp(r'^Went over the book up to chapter (\S+)$'),
    (w, m) => w.thinkingRecapToDone(m[1]),
  ),
  (RegExp(r'^Looking through your library$'), (w, _) => w.thinkingLibraryDoing),
  (RegExp(r'^Looked through your library$'), (w, _) => w.thinkingLibraryDone),
  (
    RegExp(r'^Looking through your other chats$'),
    (w, _) => w.thinkingChatsDoing,
  ),
  (RegExp(r'^Looked through your other chats$'), (w, _) => w.thinkingChatsDone),
  (RegExp(r'^Reading your notes$'), (w, _) => w.thinkingNotesDoing),
  (RegExp(r'^Read your notes$'), (w, _) => w.thinkingNotesDone),
  (RegExp(r'^Reading back over this chat$'), (w, _) => w.thinkingChatDoing),
  (RegExp(r'^Read back over this chat$'), (w, _) => w.thinkingChatDone),
  (RegExp(r'^Keeping something for next time$'), (w, _) => w.thinkingKeepDoing),
  (RegExp(r'^Kept something for next time$'), (w, _) => w.thinkingKeepDone),
  (RegExp(r'^Forgetting what you asked$'), (w, _) => w.thinkingForgetDoing),
  (RegExp(r'^Forgot what you asked$'), (w, _) => w.thinkingForgetDone),
  (RegExp(r'^Reading the passage$'), (w, _) => w.thinkingPassageDoing),
  (RegExp(r'^Read the passage$'), (w, _) => w.thinkingPassageDone),
  (RegExp(r'^Looking up (.+)$'), (w, m) => w.thinkingNameDoing(m[1])),
  (RegExp(r'^Looked up (.+)$'), (w, m) => w.thinkingNameDone(m[1])),
  (RegExp(r'^Looked it up$'), (w, _) => w.thinkingLooked),
  (RegExp('^You haven[\'’]t read that far yet\$'), (w, _) => w.thinkingNotRead),
  (
    RegExp(r'^You keep this book private from AI$'),
    (w, _) => w.thinkingPrivate,
  ),
  (RegExp(r'^This chat is about one book only$'), (w, _) => w.thinkingOneBook),
  (RegExp(r'^AI is turned off for you'), (w, _) => w.thinkingOff),
  (RegExp(r'^That looks private'), (w, _) => w.thinkingKeptOut),
  (RegExp('^You didn[\'’]t ask'), (w, _) => w.thinkingNotAsked),
  (
    RegExp(r'^This answer has used all its lookups$'),
    (w, _) => w.thinkingSpent,
  ),
  (RegExp(r'^Not finished$'), (w, _) => w.thinkingUnfinished),
  (RegExp(r'^No matches$'), (w, _) => w.thinkingNoMatches),
  (RegExp(r'^1 match$'), (w, _) => w.thinkingOneMatch),
  (RegExp(r'^([\d,]+) matches$'), (w, m) => w.thinkingMatches(m[1])),
  (RegExp(r'^Not met yet$'), (w, _) => w.thinkingNotMet),
  (RegExp(r'^1 mention$'), (w, _) => w.thinkingOneMention),
  (RegExp(r'^([\d,]+) mentions$'), (w, m) => w.thinkingMentions(m[1])),
  (RegExp(r'^1 note$'), (w, _) => w.thinkingOneNote),
  (RegExp(r'^([\d,]+) notes$'), (w, m) => w.thinkingNotes(m[1])),
];

final _chapter = RegExp(r'chapter (\S+)$');

extension ThinkingWords on ReaderStrings {
  String said(String line) => _known(line) ?? line;

  String? _known(String line) {
    for (final (pattern, phrase) in _phrases) {
      final found = pattern.firstMatch(line);
      if (found != null) return phrase(this, found);
    }
    return null;
  }

  String doing(ThinkingStep step) =>
      step.state == LookState.refused ? told(step) : said(step.doing);

  String told(ThinkingStep step) {
    if (step.state != LookState.refused || !step.chapter) {
      return said(step.label);
    }
    final closed = _closed(step);
    return closed == null ? said(step.label) : thinkingClosed(closed);
  }

  static String? _closed(ThinkingStep step) =>
      _chapter.firstMatch(step.label)?[1];

  String? foundBy(ThinkingStep step, {int? chapter}) {
    final result = step.result?.trim() ?? '';
    if (result.isEmpty) return null;
    if (step.state == LookState.done && step.reads) return null;
    final line =
        _known(result) ??
        (step.state == LookState.failed ? thinkingDidNotWork : result);
    return step.state == LookState.refused &&
            step.chapter &&
            chapter != null &&
            chapter < (int.tryParse(_closed(step) ?? '') ?? 0) &&
            line == thinkingNotRead
        ? thinkingClosedWhy(chapter)
        : line;
  }

  String waiting(ThinkingItem item) => switch (item) {
    (words: _, :final ThinkingStep step) => doing(step),
    (words: '', step: _) => composerThinking,
    _ => item.words,
  };

  String waitingAloud(ThinkingItem item) =>
      item.step == null ? composerThinking : doing(item.step!);

  String settled(Thinking thinking, {bool aloud = false}) {
    final chapters = thinking.chapters.toList();
    final step = chapters.firstOrNull ?? thinking.lookedUp;
    final looked = chapters.length > 1
        ? thinkingReadChapters(chapters.length)
        : step == null
        ? null
        : told(step);
    final spent = switch (thinking.seconds) {
      _ when !thinking.stopped && !thinking.thought => null,
      null => thinking.stopped ? thinkingStoppedEarly : thinkingDone,
      final seconds when thinking.stopped => thinkingStopped(
        _time(seconds, aloud: aloud),
      ),
      final seconds => thinkingFor(_time(seconds, aloud: aloud)),
    };
    final line = [?spent, ?looked].join(aloud ? '. ' : ' · ');
    return line.isNotEmpty
        ? line
        : switch (thinking.steps.lastOrNull) {
            final last? => told(last),
            null => thinkingDone,
          };
  }

  String _time(int seconds, {required bool aloud}) {
    final (minutes, rest) = (seconds ~/ 60, seconds % 60);
    if (!aloud) {
      return minutes == 0
          ? '$seconds s'
          : '$minutes:${rest.toString().padLeft(2, '0')}';
    }
    return [
      if (minutes > 0)
        minutes == 1 ? thinkingOneMinute : thinkingMinutes(minutes),
      if (rest > 0 || minutes == 0)
        rest == 1 ? thinkingOneSecond : thinkingSeconds(rest),
    ].join(' ');
  }
}
