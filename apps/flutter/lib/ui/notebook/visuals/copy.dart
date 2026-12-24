import '../../../domain/notebook_visuals/note_source.dart';
import '../../../domain/notebook_visuals/tidying.dart';

abstract interface class NotebookCopy {
  String chapter(int number);
  String get chapterSlider;
  String get notYet;
  String get openMap;
  String relation(String words, String other);
  String source(NoteSource source);
  String sources(int count);
  String openSource(String label);

  String get madeOfIt;
  String keptNotes(int count);
  String get littleToGoOn;
  String get wondered;
  String get stillOpen;
  String get changedMind;
  String get meetsAnother;
  String get before;
  String get after;
  String showAll(int count);
  String get showFewer;

  String get keptWhileReading;
  String scraps(int count);
  String moreScraps(int count);
  String get tidied;
  String tidiedInto(TidyCount count);
  String get idea;
  String get person;
  String get question;
  String keptFrom(int count);
  String linkedTo(String title);
  String get filedWithPeople;
  String get waiting;
  String get undo;
  String get undoing;
  String get putBack;
  String leftAlone(int count);

  String get layoutKept;
  String get layoutQuestions;
  String get layoutCards;
  String get inShort;

  String get rules;
  String get addRule;
  String get ruleHint;
  String get removeRule;
  String get done;

  String get way;
  String get wayOwn;
  String get wayAbout;
  String get waySample;
  String get wayNow;
  String get layoutKeptAbout;
  String get layoutQuestionsAbout;
  String get layoutCardsAbout;
  String get wayKeep;
  String get wayNotNow;
  String get wayChanged;
  String get ruleFresh;
  String get ruleShow;
  String get ruleLooking;
  String get ruleApply;
  String get ruleLeave;
  String get ruleAll;
  String get wayTalk;
  String get wayTalkAbout;
  String ruleTrial(String rule);
  String ruleNewer(String rule);
  String ruleOnly(String title);
  String ruleNewerIn(String title, String rule);
  String ruleLeftOut(int count);
  String get ruleHere;
  String get ruleChanged;
  String get ruleAlready;
  String get wayReady;
}
