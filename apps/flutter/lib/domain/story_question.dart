import 'story_book.dart';

enum QuestionKind { order, voice, gap, place, pairs, explain }

typedef StoryChoice = ({
  String id,
  String text,
  int chapter,
  double at,
  String anchor,
});

class StoryQuestion {
  const StoryQuestion({
    required this.id,
    required this.kind,
    required this.prompt,
    required this.line,
    required this.choices,
    required this.others,
    required this.answer,
    required this.note,
    required this.passage,
    required this.lit,
    required this.chapter,
    required this.at,
    this.about = '',
  });

  static StoryQuestion? of(StoryRow row) {
    final kind = QuestionKind.values
        .where((kind) => kind.name == row['kind'])
        .firstOrNull;
    if (kind == null) return null;
    return StoryQuestion(
      id: row.words('id'),
      kind: kind,
      prompt: row.words('prompt'),
      line: row.words('line'),
      choices: _choices(row['choices']),
      others: _choices(row['others']),
      answer: row.all('answer'),
      note: row.words('note'),
      passage: row.words('passage'),
      lit: row.words('lit'),
      chapter: row.count('chapter', 1),
      at: row.amount('at', .5).clamp(0, 1),
      about: row.words('about'),
    );
  }

  static List<StoryChoice> _choices(Object? raw) => [
    for (final row in storyRows(raw))
      (
        id: row.words('id'),
        text: row.words('text'),
        chapter: row.count('chapter'),
        at: row.amount('at', .5),
        anchor: row.words('anchor'),
      ),
  ];

  final String id, prompt, line, note, passage, lit, about;
  final QuestionKind kind;
  final List<StoryChoice> choices, others;
  final List<String> answer;
  final int chapter;
  final double at;

  StoryChoice? choice(String id) =>
      [...choices, ...others].where((c) => c.id == id).firstOrNull;

  bool right(List<String> given) {
    if (given.length != answer.length) return false;
    for (var i = 0; i < given.length; i++) {
      if (given[i] != answer[i]) return false;
    }
    return true;
  }
}

String _plain(String text) => text
    .replaceAll(RegExp('[\u2018\u2019]'), "'")
    .replaceAll(RegExp('[\u201c\u201d]'), '"')
    .replaceAll(RegExp(r'\s+'), ' ')
    .toLowerCase();

int _times(String text, String part) =>
    part.isEmpty ? 0 : _plain(part).allMatches(_plain(text)).length;

bool _word(String text, String word) => RegExp(
  '(?<![a-z])${RegExp.escape(_plain(word))}(?![a-z])',
).hasMatch(_plain(text));

String? questionFault(
  StoryQuestion q,
  StoryBook book, {
  List<StoryPerson> people = const [],
}) {
  if (q.prompt.isEmpty) return 'no question';
  if (q.passage.isEmpty) return 'no passage';
  if (!book.read(q.chapter, q.at)) return 'past the reader';
  if (q.lit.isNotEmpty && _times(q.passage, q.lit) != 1) {
    return 'the answer is not in the passage once';
  }
  final ids = [for (final c in q.choices) c.id];
  if (ids.toSet().length != ids.length) return 'two choices are the same';
  final texts = {for (final c in q.choices) _plain(c.text)};
  if (texts.length != ids.length) return 'two choices read the same';
  return switch (q.kind) {
    QuestionKind.order => _orderFault(q, book),
    QuestionKind.voice => _voiceFault(q, people),
    QuestionKind.gap => _gapFault(q),
    QuestionKind.place => q.lit.isEmpty ? 'nothing to place' : null,
    QuestionKind.pairs => _pairsFault(q),
    QuestionKind.explain => q.choices.isEmpty ? 'nothing to listen for' : null,
  };
}

String? _orderFault(StoryQuestion q, StoryBook book) {
  if (q.choices.length < 3) return 'too few to order';
  if (q.answer.length != q.choices.length) return 'some are left out';
  if (q.choices.every((c) => c.anchor.isNotEmpty)) return _chainFault(q);
  (int, double)? last;
  for (final id in q.answer) {
    final c = q.choice(id);
    if (c == null || !book.read(c.chapter, c.at)) return 'past the reader';
    if (last != null &&
        (c.chapter < last.$1 || c.chapter == last.$1 && c.at - last.$2 < .02)) {
      return 'the book does not put these in order';
    }
    last = (c.chapter, c.at);
  }
  return null;
}

String? _chainFault(StoryQuestion q) {
  final passage = _plain(q.passage);
  var from = -1;
  for (final id in q.answer) {
    final anchor = _plain(q.choice(id)?.anchor ?? '');
    final at = anchor.isEmpty ? -1 : passage.indexOf(anchor);
    if (at <= from) return 'the passage does not put these in order';
    from = at;
  }
  return null;
}

String? _voiceFault(StoryQuestion q, List<StoryPerson> people) {
  if (q.answer.length != 1 || q.choices.length < 3) return 'not one answer';
  final outside = _plain(q.passage).replaceAll(_plain(q.line), ' ');
  bool named(String id) {
    final person = people.where((p) => p.id == id).firstOrNull;
    final short = person?.short ?? q.choice(id)?.text ?? '';
    return short.isNotEmpty && _word(outside, short);
  }

  if (_times(q.passage, q.line) != 1) return 'not the words of the book';
  if (!named(q.answer.single)) return 'the passage does not name the speaker';
  for (final c in q.choices) {
    if (c.id != q.answer.single && named(c.id)) {
      return 'the passage names someone else too';
    }
  }
  return null;
}

String? _gapFault(StoryQuestion q) {
  if (q.answer.length != 1 || !q.line.contains('___')) return 'no gap';
  final word = q.choice(q.answer.single)?.text ?? '';
  if (_times(q.passage, q.line.replaceFirst('___', word)) != 1) {
    return 'not the words of the book';
  }
  for (final c in q.choices) {
    if (c.id != q.answer.single && _word(q.passage, c.text)) {
      return 'another choice is in the passage';
    }
  }
  return null;
}

String? _pairsFault(StoryQuestion q) {
  if (q.choices.length != q.others.length) return 'uneven pairs';
  if (q.answer.length != q.choices.length) return 'some are left out';
  if (q.answer.toSet().length != q.answer.length) return 'one answer twice';
  return null;
}
