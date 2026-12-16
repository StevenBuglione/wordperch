import '../data/api.dart';

/// In-memory launch from an open book. Links and restored chat history
/// cannot manufacture a selection or request an automatic question.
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
  String? get first => explain ? 'Explain this passage' : prompt;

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
