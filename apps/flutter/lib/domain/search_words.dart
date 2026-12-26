import 'plain_letters.dart';

final _word = RegExp(r'[\p{L}\p{N}]+', unicode: true);
const _most = 8;

List<String> searchWords(String text) => [
  for (final word in _word.allMatches(plainLetters(text))) word[0]!,
];

bool wordsFind(String asked, Iterable<String?> names) {
  final wanted = searchWords(asked).take(_most);
  final words = [for (final name in names) ...searchWords(name ?? '')];
  return wanted.isNotEmpty &&
      wanted.every((one) => words.any((word) => word.startsWith(one)));
}
