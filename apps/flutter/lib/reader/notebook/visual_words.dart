import '../../domain/notebook_visuals/note_source.dart';
import '../../domain/notebook_visuals/tidying.dart';
import '../../ui/notebook/visuals/copy.dart';
import '../i18n/language.dart';

class ReaderNotebookCopy implements NotebookCopy {
  const ReaderNotebookCopy(this.words);
  final ReaderStrings words;

  @override
  String chapter(int number) => words.notebookLookChapter(number);
  @override
  String get chapterSlider => words.notebookLookChapterSlider;
  @override
  String get notYet => words.notebookLookNotYet;
  @override
  String get openMap => words.notebookLookMap;
  @override
  String relation(String words, String other) =>
      this.words.notebookLookRelation(words, other);

  @override
  String source(NoteSource source) => switch ((source.origin, source.chapter)) {
    (NoteOrigin.highlighted, null) => words.notebookLookHighlighted,
    (NoteOrigin.highlighted, final at) => words.notebookLookHighlightedIn(at),
    (NoteOrigin.said, null) => words.notebookLookSaid,
    (NoteOrigin.said, final at) => words.notebookLookSaidIn(at),
    (NoteOrigin.asked, null) => words.notebookLookAsked,
    (NoteOrigin.asked, final at) => words.notebookLookAskedIn(at),
    (NoteOrigin.wrote, null) => words.notebookLookWrote,
    (NoteOrigin.wrote, final at) => words.notebookLookWroteIn(at),
    (NoteOrigin.book, null) => words.notebookLookBook,
    (NoteOrigin.book, final at) => words.notebookLookBookIn(at),
  };

  @override
  String sources(int count) => words.notebookLookSources(count, count);
  @override
  String openSource(String label) => words.notebookLookOpenSource(label);

  @override
  String get madeOfIt => words.notebookLookMade;
  @override
  String keptNotes(int count) => words.notebookLookKept(count, count);
  @override
  String get littleToGoOn => words.notebookLookLittle;
  @override
  String get wondered => words.notebookLookWondered;
  @override
  String get stillOpen => words.notebookLookStillOpen;
  @override
  String get changedMind => words.notebookLookChanged;
  @override
  String get meetsAnother => words.notebookLookMeets;
  @override
  String get before => words.notebookLookBefore;
  @override
  String get after => words.notebookLookAfter;
  @override
  String showAll(int count) => words.notebookLookShowAll(count);
  @override
  String get showFewer => words.notebookLookShowFewer;

  @override
  String get keptWhileReading => words.notebookLookReadingKept;
  @override
  String scraps(int count) => words.notebookLookScraps(count, count);
  @override
  String moreScraps(int count) => words.notebookLookMoreScraps(count, count);
  @override
  String get tidied => words.notebookLookTidied;

  @override
  String tidiedInto(TidyCount count) {
    final parts = [
      if (count.ideas > 0) words.notebookLookIdeas(count.ideas, count.ideas),
      if (count.questions > 0)
        words.notebookLookQuestions(count.questions, count.questions),
    ];
    final said = parts.length < 2
        ? parts.join()
        : words.notebookLookAnd(
            parts.take(parts.length - 1).join(', '),
            parts.last,
          );
    return words.notebookLookFromScraps(count.scraps, count.scraps, said);
  }

  @override
  String get idea => words.notebookLookIdea;
  @override
  String get person => words.notebookLookPerson;
  @override
  String get question => words.notebookLookQuestion;
  @override
  String keptFrom(int count) => words.notebookLookKeptFrom(count, count);
  @override
  String linkedTo(String title) => words.notebookLookLinked(title);
  @override
  String get filedWithPeople => words.notebookLookFiledPeople;
  @override
  String get waiting => words.notebookLookWaiting;
  @override
  String get undo => words.notebookLookUndo;
  @override
  String get undoing => words.notebookLookUndoing;
  @override
  String get putBack => words.notebookLookPutBack;
  @override
  String leftAlone(int count) => words.notebookLookLeftAlone(count, count);

  @override
  String get layoutKept => words.notebookLookLayoutKept;
  @override
  String get layoutQuestions => words.notebookLookLayoutQuestions;
  @override
  String get layoutCards => words.notebookLookLayoutCards;
  @override
  String get inShort => words.notebookLookInShort;

  @override
  String get rules => words.notebookLookRules;
  @override
  String get addRule => words.notebookLookAddRule;
  @override
  String get ruleHint => words.notebookLookRuleHint;
  @override
  String get removeRule => words.notebookLookRemoveRule;
  @override
  String get done => words.notebookLookDone;

  @override
  String get way => words.notebookLookWay;
  @override
  String get wayOwn => words.notebookLookWayOwn;
  @override
  String get wayAbout => words.notebookLookWayAbout;
  @override
  String get waySample => words.notebookLookWaySample;
  @override
  String get wayNow => words.notebookLookWayNow;
  @override
  String get layoutKeptAbout => words.notebookLookLayoutKeptAbout;
  @override
  String get layoutQuestionsAbout => words.notebookLookLayoutQuestionsAbout;
  @override
  String get layoutCardsAbout => words.notebookLookLayoutCardsAbout;
  @override
  String get wayKeep => words.notebookLookWayKeep;
  @override
  String get wayNotNow => words.notebookLookWayNotNow;
  @override
  String get wayChanged => words.notebookLookWayChanged;
  @override
  String get ruleFresh => words.notebookLookRuleFresh;
  @override
  String get ruleShow => words.notebookLookRuleShow;
  @override
  String get ruleLooking => words.notebookLookRuleLooking;
  @override
  String get ruleApply => words.notebookLookRuleApply;
  @override
  String get ruleLeave => words.notebookLookRuleLeave;
  @override
  String get ruleAll => words.notebookLookRuleAll;
  @override
  String get wayTalk => words.notebookLookWayTalk;
  @override
  String get wayTalkAbout => words.notebookLookWayTalkAbout;
  @override
  String ruleTrial(String rule) => words.notebookLookRuleTrial(rule);
  @override
  String ruleNewer(String rule) => words.notebookLookRuleNewer(rule);
  @override
  String ruleOnly(String title) => words.notebookLookRuleOnly(title);
  @override
  String ruleNewerIn(String title, String rule) =>
      words.notebookLookRuleNewerIn(title, rule);
  @override
  String ruleLeftOut(int count) => words.notebookLookRuleLeftOut(count);
  @override
  String get ruleHere => words.notebookLookRuleHere;
  @override
  String get ruleChanged => words.notebookLookRuleChanged;
  @override
  String get ruleAlready => words.notebookLookRuleAlready;
  @override
  String get wayReady => words.notebookLookWayReady;
}
