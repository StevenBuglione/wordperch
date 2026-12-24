import 'story_book.dart';
import 'story_question.dart';
import 'story_words.dart';

String plainCard(StoryBook book, String told, StoryWords words) => [
  words.stopped(book.place, book.away),
  if (told.isEmpty) quoted(book.lastLine) else told,
].join('\n');

String plainRecap(
  StoryBook book,
  String title,
  String short,
  List<StoryMoment> moments,
  StoryWords words,
) => [
  [
    if (title.isNotEmpty) title,
    words.chapters(book.since, book.place),
  ].join(' · '),
  if (short.isNotEmpty) short,
  for (final m in moments)
    m.told
        ? '${words.moment(m.title, m.chapter)}. ${m.telling}'
        : '${words.chapter(m.chapter)}: ${quoted(m.line)}',
].join('\n\n');

String plainPeople(
  StoryBook book,
  List<StoryPerson> people,
  List<StoryBond> bonds,
  StoryWords words,
) => [
  words.asOf(book.place),
  for (final p in people)
    [
      '${p.name}. ${p.line}',
      for (final bond in bonds)
        if (bond.from == p.id)
          for (final other in people)
            if (other.id == bond.to) '${other.name}: ${bond.there}.',
    ].join(' '),
].join('\n\n');

String plainQuestion(
  StoryQuestion q,
  StoryWords words, {
  bool settled = false,
}) => [
  q.prompt,
  if (q.line.isNotEmpty) quoted(q.line),
  for (final c in q.choices) '• ${c.text}',
  for (final c in q.others) '• ${c.text}',
  if (settled) ...[q.note, '${quoted(q.passage)} ${words.chapter(q.chapter)}'],
].join('\n');
