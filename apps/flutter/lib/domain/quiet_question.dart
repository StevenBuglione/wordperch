import 'catch_up.dart' show BookLine;

sealed class QuietLine {
  const QuietLine(this.id, this.chapter);
  final String id;
  final int chapter;
}

class QuietAsk extends QuietLine {
  const QuietAsk(super.id, super.chapter, this.words, this.choices);
  final String words;
  final List<String> choices;
}

class QuietBack extends QuietLine {
  const QuietBack(
    super.id,
    super.chapter, {
    required this.thought,
    required this.words,
    required this.line,
  });
  final String thought, words;
  final BookLine line;
}
