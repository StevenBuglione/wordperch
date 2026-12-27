import '../../../ui/stage/copy.dart';
import '../../i18n/language.dart';

class ReaderStageCopy implements StageCopy {
  const ReaderStageCopy(this.words);
  final ReaderStrings words;

  @override
  String get here => words.liveHere;
  @override
  String get barely => words.liveBarely;
  @override
  String get never => words.liveNever;
  @override
  String get always => words.liveAlways;
  @override
  String get whatHappens => words.liveWhatHappens;
  @override
  String get chapters => words.readerChapters;
  @override
  String get unnamed => words.liveUnnamed;
  @override
  String get missing => words.liveMissing;
  @override
  String read(int count) =>
      count == 1 ? words.liveReadOne : words.liveReadMany(count);
  @override
  String some(int some, int read) => words.liveSome(some, read);
  @override
  String together(int count) =>
      count == 1 ? words.liveTogetherOne : words.liveTogetherMany(count);
  @override
  String both(int count) =>
      count == 1 ? words.liveBothOne : words.liveBothMany(count);
  @override
  String chapter(int number) => words.liveChapter(number);
  @override
  String inChapter(int number) => words.liveInChapter(number);
  @override
  String tellMe(String name) => words.liveTellMe(name);
  @override
  String who(String name) => words.liveWho(name);
  @override
  String what(String name) => words.liveWhat(name);
  @override
  String onePoint(String one) => words.liveOnePoint(one);
  @override
  String manyPoint(String count, String many) =>
      words.liveManyPoint(count, many);
  @override
  String leftOf(String count, String many) => words.liveLeftOf(count, many);
  @override
  String million(String count) => words.liveMillion(count);
  @override
  String billion(String count) => words.liveBillion(count);
  @override
  String after(String many, String time, String unit) =>
      words.liveAfter(many, time, unit);
  @override
  String setTo(String label, String value) => words.liveSetTo(label, value);
}
