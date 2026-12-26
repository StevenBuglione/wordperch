const shortenedWords = [
  'Mr',
  'Mrs',
  'Ms',
  'Dr',
  'St',
  'Sr',
  'Sra',
  'Srta',
  'Jr',
  'vs',
  'Prof',
  'Rev',
  'Hon',
  'Messrs',
  'Mme',
  'Mlle',
  'Col',
  'Capt',
  'Gen',
  'Lt',
  'Sgt',
  'Maj',
  'Esq',
  'Dña',
  'Ud',
  'Uds',
  'etc',
  'viz',
];
final _shortened = '${shortenedWords.join('|')}|[A-HJ-Z]';
final _end = RegExp(
  '(?<!(?<![\\p{L}\\p{N}])(?:$_shortened))[.!?…]["”’)]*\\s+(?!\\p{Ll})',
  unicode: true,
);

final _cut = RegExp('(?<![\\p{L}\\p{N}])(?:$_shortened)[.]\$', unicode: true);

bool endsShortened(String words) => _cut.hasMatch(words);

List<String> sentencesOf(String words) {
  final found = <String>[];
  var from = 0;
  for (final match in _end.allMatches(words)) {
    final piece = words.substring(from, match.end).trim();
    from = match.end;
    if (piece.isEmpty) continue;
    if (found.isNotEmpty && found.last.length < 14) {
      found.last = '${found.last} $piece';
    } else {
      found.add(piece);
    }
  }
  final rest = words.substring(from).trim();
  if (rest.isNotEmpty) found.add(rest);
  return found;
}
