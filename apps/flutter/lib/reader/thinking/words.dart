import '../../domain/thinking.dart';
import '../i18n/language.dart';

typedef _Phrase = String Function(ReaderStrings words, RegExpMatch found);

int _number(String shown) => int.parse(shown.replaceAll(',', ''));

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
  (RegExp(r'^Looking through your notebook$'), (w, _) => w.aiLookNotebookDoing),
  (RegExp(r'^Looked through your notebook$'), (w, _) => w.aiLookNotebookDone),
  (RegExp(r'^Reading a page of your notebook$'), (w, _) => w.aiLookPageDoing),
  (RegExp(r'^Read a page of your notebook$'), (w, _) => w.aiLookPageDone),
  (RegExp(r'^Writing a new page$'), (w, _) => w.aiLookNewPageDoing),
  (RegExp(r'^Wrote a new page$'), (w, _) => w.aiLookNewPageDone),
  (RegExp(r'^Writing on your page$'), (w, _) => w.aiLookChangeDoing),
  (RegExp(r'^Wrote on your page$'), (w, _) => w.aiLookChangeDone),
  (RegExp(r'^Linking two pages$'), (w, _) => w.aiLookLinkDoing),
  (RegExp(r'^Linked two pages$'), (w, _) => w.aiLookLinkDone),
  (RegExp(r'^Undoing the last change$'), (w, _) => w.aiLookUndoDoing),
  (RegExp(r'^Undid the last change$'), (w, _) => w.aiLookUndoDone),
  (
    RegExp(r'^Looking at how your notes are kept$'),
    (w, _) => w.aiLookRulesDoing,
  ),
  (RegExp(r'^Looked at how your notes are kept$'), (w, _) => w.aiLookRulesDone),
  (
    RegExp(r'^Changing how your notes are kept$'),
    (w, _) => w.aiLookNewRulesDoing,
  ),
  (
    RegExp(r'^Changed how your notes are kept$'),
    (w, _) => w.aiLookNewRulesDone,
  ),
  (RegExp(r'^Trying it on one of your pages$'), (w, _) => w.aiLookTryDoing),
  (RegExp(r'^Tried it on one of your pages$'), (w, _) => w.aiLookTryDone),
  (RegExp(r'^Doing what you answered$'), (w, _) => w.aiLookAnsweredDoing),
  (RegExp(r'^Did what you answered$'), (w, _) => w.aiLookAnsweredDone),
  (
    RegExp(r'^You changed it first, so your words stayed$'),
    (w, _) => w.aiLookYoursStayed,
  ),
  (RegExp(r'^Nothing is changed yet$'), (w, _) => w.aiLookUnchanged),
  (RegExp(r'^Writing “(.+)”$'), (w, m) => w.aiLookNamedPageDoing(m[1])),
  (RegExp(r'^Wrote “(.+)”$'), (w, m) => w.aiLookNamedPageDone(m[1])),
  (RegExp(r'^Looking at your helpers$'), (w, _) => w.aiLookHelpersDoing),
  (RegExp(r'^Looked at your helpers$'), (w, _) => w.aiLookHelpersDone),
  (RegExp(r'^Looking at one of your helpers$'), (w, _) => w.aiLookHelperDoing),
  (RegExp(r'^Looked at one of your helpers$'), (w, _) => w.aiLookHelperDone),
  (
    RegExp(r'^Working out a change to your helper$'),
    (w, _) => w.aiLookHelperChangeDoing,
  ),
  (
    RegExp(r'^Worked out a change to your helper$'),
    (w, _) => w.aiLookHelperChangeDone,
  ),
  (RegExp(r'^Drawing a picture$'), (w, _) => w.aiDoPictureDoing),
  (RegExp(r'^Drew a picture$'), (w, _) => w.aiDoPictureDone),
  (RegExp(r'^Changing the picture$'), (w, _) => w.aiDoRedrawDoing),
  (RegExp(r'^Changed the picture$'), (w, _) => w.aiDoRedrawDone),
  (RegExp(r'^Pointing at something$'), (w, _) => w.aiDoPointDoing),
  (RegExp(r'^Pointed at something$'), (w, _) => w.aiDoPointDone),
  (RegExp(r'^Asking you something$'), (w, _) => w.aiDoAskDoing),
  (RegExp(r'^Asked you something$'), (w, _) => w.aiDoAskDone),
  (RegExp(r'^Going on with the book$'), (w, _) => w.aiDoGoOnDoing),
  (RegExp(r'^Went on with the book$'), (w, _) => w.aiDoGoOnDone),
  (RegExp(r'^Ending the conversation$'), (w, _) => w.aiDoFinishDoing),
  (RegExp(r'^Ended the conversation$'), (w, _) => w.aiDoFinishDone),
  (RegExp(r'^Going back$'), (w, _) => w.aiDoBackDoing),
  (RegExp(r'^Went back$'), (w, _) => w.aiDoBackDone),
  (RegExp(r'^Going forward$'), (w, _) => w.aiDoForwardDoing),
  (RegExp(r'^Went forward$'), (w, _) => w.aiDoForwardDone),
  (RegExp(r'^Going to a chapter$'), (w, _) => w.aiDoChapterDoing),
  (RegExp(r'^Went to a chapter$'), (w, _) => w.aiDoChapterDone),
  (RegExp(r'^Going back to your place$'), (w, _) => w.aiDoPlaceDoing),
  (RegExp(r'^Went back to your place$'), (w, _) => w.aiDoPlaceDone),
  (RegExp(r'^Pausing the reading$'), (w, _) => w.aiDoPauseDoing),
  (RegExp(r'^Paused the reading$'), (w, _) => w.aiDoPauseDone),
  (RegExp(r'^Starting to read aloud$'), (w, _) => w.aiDoAloudDoing),
  (RegExp(r'^Started reading aloud$'), (w, _) => w.aiDoAloudDone),
  (RegExp(r'^Bookmarking the passage$'), (w, _) => w.aiDoBookmarkDoing),
  (RegExp(r'^Bookmarked the passage$'), (w, _) => w.aiDoBookmarkDone),
  (RegExp(r'^Writing a note$'), (w, _) => w.aiDoNoteDoing),
  (RegExp(r'^Wrote a note$'), (w, _) => w.aiDoNoteDone),
  (RegExp(r'^Asked you first$'), (w, _) => w.aiDoAskedFirst),
  (RegExp(r'^Not confirmed yet$'), (w, _) => w.aiDoUnconfirmed),
  (RegExp(r'^Saved$'), (w, _) => w.aiDoSaved),
  (RegExp(r'^Already there$'), (w, _) => w.aiDoAlready),
  (RegExp(r'^Nowhere further to go$'), (w, _) => w.aiDoEdge),
  (RegExp(r'^Done$'), (w, _) => w.aiDoDid),
  (RegExp(r'^Done, in chapter (.+)$'), (w, m) => w.aiDoDidChapter(m[1])),
  (RegExp(r'^Done, in (.+)$'), (w, m) => w.aiDoDidIn(m[1])),
  (RegExp(r'^Looking up a name$'), (w, _) => w.aiLookNameDoing),
  (RegExp(r'^Looked up a name$'), (w, _) => w.aiLookNameDone),
  (RegExp(r'^The passage on screen$'), (w, _) => w.aiLookOnScreen),
  (RegExp(r'^Read$'), (w, _) => w.aiLookRead),
  (RegExp(r'^Written$'), (w, _) => w.aiLookWritten),
  (RegExp(r'^Changed$'), (w, _) => w.aiLookChanged),
  (RegExp(r'^Undone$'), (w, _) => w.aiLookUndone),
  (
    RegExp(r'^Undone, except what you changed since$'),
    (w, _) => w.aiLookUndonePartly,
  ),
  (RegExp(r'^Kept$'), (w, _) => w.aiLookKept),
  (RegExp(r'^Removed$'), (w, _) => w.aiLookRemoved),
  (RegExp(r'^Left as it was$'), (w, _) => w.aiLookLeft),
  (RegExp(r'^Waits for your Keep$'), (w, _) => w.aiLookWaits),
  (RegExp('^Kept for this book[\'’]s chats\$'), (w, _) => w.aiLookKeptBook),
  (
    RegExp('^Kept for this project[\'’]s chats\$'),
    (w, _) => w.aiLookKeptProject,
  ),
  (
    RegExp('^Forgotten for this book[\'’]s chats\$'),
    (w, _) => w.aiLookForgottenBook,
  ),
  (
    RegExp('^Forgotten for this project[\'’]s chats\$'),
    (w, _) => w.aiLookForgottenProject,
  ),
  (
    RegExp(r'^([\d,]+) books?$'),
    (w, m) => w.aiLookBooks(_number(m[1]!), _number(m[1]!)),
  ),
  (
    RegExp(r'^([\d,]+) pages?$'),
    (w, m) => w.aiLookPages(_number(m[1]!), _number(m[1]!)),
  ),
  (
    RegExp(r'^([\d,]+) chats?$'),
    (w, m) => w.aiLookChats(_number(m[1]!), _number(m[1]!)),
  ),
  (
    RegExp(r'^([\d,]+) helpers?$'),
    (w, m) => w.aiLookHelpers(_number(m[1]!), _number(m[1]!)),
  ),
  (
    RegExp(r'^([\d,]+) chapters?$'),
    (w, m) => w.aiLookChapters(_number(m[1]!), _number(m[1]!)),
  ),
  (RegExp(r'^Sent your message to (.+)$'), (w, m) => w.aiStepSentMessage(m[1])),
  (RegExp(r'^Sent your notes to (.+)$'), (w, m) => w.aiStepSentNotes(m[1])),
  (
    RegExp('^Sent the book[\'’]s details to (.+)\$'),
    (w, m) => w.aiStepSentDetails(m[1]),
  ),
  (
    RegExp(r'^Sent (\d+) passages? to (.+)$'),
    (w, m) => w.aiStepSentPassages(_number(m[1]!), _number(m[1]!), m[2]),
  ),
  (
    RegExp(r'^Read (\d+) passages?$'),
    (w, m) => w.aiStepReadPassages(_number(m[1]!), _number(m[1]!)),
  ),
  (
    RegExp(r'^Read (\d+) notes?$'),
    (w, m) => w.aiStepReadNotes(_number(m[1]!), _number(m[1]!)),
  ),
  (
    RegExp(r'^Read (\d+) passages? and (\d+) notes?$'),
    (w, m) => w.aiStepReadBoth(
      w.aiCountPassages(_number(m[1]!), _number(m[1]!)),
      w.aiCountNotes(_number(m[2]!), _number(m[2]!)),
    ),
  ),
  (
    RegExp('^That book isn[\'’]t open in this project\$'),
    (w, _) => w.aiStepNotInProject,
  ),
  (
    RegExp(r'^It uses a book you keep private from AI$'),
    (w, _) => w.aiStepHelperPrivate,
  ),
  (RegExp(r'^Helpers are turned off for you'), (w, _) => w.aiStepHelpersOff),
  (RegExp(r'^Looking it up$'), (w, _) => w.aiStepLooking),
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
  (RegExp(r'^Go back$'), (w, _) => w.aiActBack),
  (RegExp(r'^Go forward$'), (w, _) => w.aiActForward),
  (RegExp(r'^Go to a chapter$'), (w, _) => w.aiActChapter),
  (RegExp(r'^Return to their place$'), (w, _) => w.aiActReturn),
  (RegExp(r'^Pause reading aloud$'), (w, _) => w.aiActPause),
  (RegExp(r'^Read aloud$'), (w, _) => w.aiActAloud),
  (RegExp(r'^Bookmark this passage$'), (w, _) => w.aiActBookmark),
  (RegExp(r'^Write a note$'), (w, _) => w.aiActNote),
  (RegExp(r'^Undo$'), (w, _) => w.aiActUndo),
  (RegExp(r'^Asked you first$'), (w, _) => w.aiActAsked),
  (RegExp(r'^Not confirmed yet$'), (w, _) => w.aiActSent),
  (RegExp(r'^Saved$'), (w, _) => w.aiActSaved),
  (RegExp(r'^Already there$'), (w, _) => w.aiActAlready),
  (RegExp(r'^Nowhere further to go$'), (w, _) => w.aiActEdge),
  (RegExp(r'^Done$'), (w, _) => w.aiActDone),
  (RegExp(r'^Done, in chapter (.+)$'), (w, m) => w.aiActDoneChapter(m[1])),
  (RegExp(r'^Done, in (.+)$'), (w, m) => w.aiActDoneIn(m[1])),
  (RegExp(r'^Chapter (\S+)$'), (w, m) => w.liveChapter(m[1])),
  (
    RegExp(r'^Chapter (\S+) of (\S+)$'),
    (w, m) => w.tvReaderChapterOf(m[1], m[2]),
  ),
  (
    RegExp(r'^Chapters (\S+)–(\S+)$'),
    (w, m) => w.aiLookChaptersRange(m[1], m[2]),
  ),
  (RegExp(r'^Its outline$'), (w, _) => w.aiLookOutline),
  (
    RegExp(r'^Outline of chapter (\S+)$'),
    (w, m) => w.aiLookOutlineChapter(m[1]),
  ),
  (RegExp(r'^Outline of (.+)$'), (w, m) => w.aiLookOutlineOf(m[1])),
  (
    RegExp(r'^([\d,]+) parts?$'),
    (w, m) => w.aiLookParts(_number(m[1]!), _number(m[1]!)),
  ),
  (
    RegExp(r'^([\d,]+) parts? read$'),
    (w, m) => w.aiLookPartsRead(_number(m[1]!), _number(m[1]!)),
  ),
  (
    RegExp(r'^([\d,]+) words?$'),
    (w, m) => w.aiLookWords(_number(m[1]!), _number(m[1]!)),
  ),
  (RegExp(r'^1 note$'), (w, _) => w.thinkingOneNote),
  (RegExp(r'^([\d,]+) notes$'), (w, m) => w.thinkingNotes(m[1])),
];

final _inBook = RegExp(r'^(.+) in “([^“”]+)”$');
final _overBook = RegExp(
  r'^(Searching|Searched|Going over|Went over) “([^“”]+)”(.*)$',
);

final _chapter = RegExp(r'chapter (\S+)$');

extension ThinkingWords on ReaderStrings {
  String said(String line) => _known(line) ?? line;

  String? _known(String line) {
    if (_inBook.firstMatch(line) case final found?) {
      final looked = _known(found[1]!);
      if (looked != null) {
        return notesHighlightsLine(looked, thinkingNamedBook(found[2]));
      }
    }
    if (_overBook.firstMatch(line) case final found?) {
      if (asWritten) return line;
      final looked = _known('${found[1]} the book${found[3]}');
      final at = looked?.lastIndexOf(aiLookTheBook) ?? -1;
      if (looked != null && at >= 0) {
        return looked.replaceRange(
          at,
          at + aiLookTheBook.length,
          thinkingNamedBook(found[2]),
        );
      }
    }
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
            line == thinkingNotRead
        ? switch (chapter) {
            null => thinkingClosedStill,
            final here when here < (int.tryParse(_closed(step) ?? '') ?? 0) =>
              thinkingClosedWhy(here),
            _ => line,
          }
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
