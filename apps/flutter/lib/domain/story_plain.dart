import 'story_book.dart';
import 'story_question.dart';
import 'story_words.dart';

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
