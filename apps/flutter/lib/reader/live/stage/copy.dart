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
  String read(int count) =>
      count == 1 ? words.liveReadOne : words.liveReadMany(count);
  @override
  String some(int some, int read) => words.liveSome(some, read);
  @override
  String together(int count) =>
      count == 1 ? words.liveTogetherOne : words.liveTogetherMany(count);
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
  String oneBand(String time, String unit) => words.liveOneBand(time, unit);
  @override
  String after(String many, String time, String unit) =>
      words.liveAfter(many, time, unit);
  @override
  String setTo(String label, String value) => words.liveSetTo(label, value);
}
