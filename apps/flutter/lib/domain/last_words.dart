final _dangling = RegExp(
  r'\s+(?:Mr|Mrs|Ms|Dr|St|Sr|Sra|Prof|Rev|Capt|Col|Gen|Lt)\.$',
);

String lastWords(String passage, Iterable<String> headings) {
  var words = passage.trim();
  for (final heading in headings) {
    if (heading.isEmpty || words.length <= heading.length) continue;
    final start = words.substring(0, heading.length);
    final next = words[heading.length];
    if (start.toLowerCase() == heading.toLowerCase() && next.trim().isEmpty) {
      words = words.substring(heading.length).trim();
      break;
    }
  }
  return words.replaceFirst(_dangling, '…');
}
