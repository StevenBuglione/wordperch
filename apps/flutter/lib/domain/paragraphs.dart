typedef Paragraph = ({int start, int end, String text});

List<Paragraph> paragraphsOf(String source) => [
  for (final line in RegExp(r'[^\n]+').allMatches(source))
    if (line[0]!.trim().isNotEmpty)
      (
        start: line.start + line[0]!.length - line[0]!.trimLeft().length,
        end: line.start + line[0]!.trimRight().length,
        text: line[0]!.trim(),
      ),
];
