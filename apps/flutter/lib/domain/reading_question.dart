import 'wire_values.dart';

class ReadingQuestion {
  const ReadingQuestion({
    this.prompt,
    this.chapter,
    this.quote,
    this.explain = false,
  });
  final String? prompt, quote;
  final int? chapter;
  final bool explain;
  String get mode => explain ? 'explain' : 'ask';

  Json? selection(String book) => quote == null
      ? null
      : {
          'kind': 'selection',
          'label': 'Selected passage',
          'book': book,
          'upToChapter': ?chapter,
          'quote': quote,
        };
}
