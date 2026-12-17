import '../data/api.dart';
import 'study_entry.dart';

enum CatchUpAsk {
  recap("Give me a two-minute recap of what I've read so far."),
  cast("Who's who so far? Just the people I've met."),
  resume('Resume my quiz.'),
  quiz("Quiz me: five quick questions on what I've read so far.");

  const CatchUpAsk(this.prompt);
  final String prompt;
}

bool placedPassage(Json item) {
  final anchor = item['href'] as String? ?? '';
  final at = anchor.lastIndexOf('#');
  return {'note', 'highlight'}.contains(item['kind']) &&
      (item['revision'] as int? ?? 0) > 0 &&
      (item['id'] as String? ?? '').trim().isNotEmpty &&
      (item['bookId'] as String? ?? '').trim().isNotEmpty &&
      (item['quote'] as String? ?? '').trim().isNotEmpty &&
      at > 0 &&
      anchor.substring(0, at).trim().isNotEmpty &&
      (int.tryParse(anchor.substring(at + 1), radix: 10) ?? -1) >= 0;
}

/// Only a pointer crosses from Home to Notebook. The current revision must
/// resolve from the reader's own Notebook before any passage can be opened.
typedef SavedTarget = ({String id, String book, int revision, String label});

SavedTarget? savedTarget(Json item) {
  if (item['kind'] != 'note' ||
      item['placement'] == 'review' ||
      !placedPassage(item)) {
    return null;
  }
  final suffix = StudyEntry.parse(item['body'] as String? ?? '').suffix;
  if (suffix.isEmpty) return null;
  return (
    id: item['id'] as String,
    book: item['bookId'] as String,
    revision: item['revision'] as int,
    label: suffix.endsWith('#recap') ? 'Saved recap' : 'Saved explanation',
  );
}

Iterable<SavedTarget> recentStudy(String book, Iterable<Json> notes) sync* {
  final seen = <String>{};
  for (final n in notes) {
    final target = savedTarget(n);
    if (target != null && target.book == book && seen.add(target.label)) {
      yield target;
    }
  }
}
