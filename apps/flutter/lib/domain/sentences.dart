final _end = RegExp(
  r'(?<!\b(?:Mr|Mrs|Ms|Dr|St|Sr|Sra|Jr|vs))[.!?…]["”’)]*\s+',
);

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
