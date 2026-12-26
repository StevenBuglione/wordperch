import '../../data/api.dart' show Json;
import '../i18n/language.dart';

final _soundsLikeI = RegExp('^(?:[ií]|h[ií](?!e))', caseSensitive: false);

String namesTogether(ReaderStrings words, List<String> names) {
  if (names.length < 2) return names.join();
  final last = names.last;
  final before = names.take(names.length - 1).join(', ');
  return _soundsLikeI.hasMatch(last)
      ? words.studyNamesAndI(before, last)
      : words.studyNamesAnd(before, last);
}

String headingOf(ReaderStrings words, Json moment) {
  final names = (moment['names'] as List? ?? const []).cast<String>();
  return switch (moment) {
    {'kind': 'first'} when names.length == 1 => words.studyFirstMeet(
      names.single,
    ),
    {'kind': 'together'} when names.isNotEmpty => namesTogether(words, names),
    {'kind': 'note', 'written': final String written} =>
      written.isEmpty
          ? words.studyYouHighlighted
          : words.studyYouWrote(written),
    _ => moment['title'] as String,
  };
}
