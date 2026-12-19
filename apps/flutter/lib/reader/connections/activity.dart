import '../../data/api.dart';
import '../../data/reader_automations.dart';

typedef ChangeAutomation = Future<void> Function(
  Future<AutomationSummary> Function(),
);

String activityDate(int seconds) =>
    DateTime.fromMillisecondsSinceEpoch(seconds * 1000)
        .toLocal()
        .toString()
        .substring(0, 16);

String ago(int seconds, {int? now}) {
  final elapsed =
      (now ?? DateTime.now().millisecondsSinceEpoch ~/ 1000) - seconds;
  return switch (elapsed) {
    < 60 => 'just now',
    < 3600 => '${elapsed ~/ 60} min ago',
    < 86400 => '${elapsed ~/ 3600} h ago',
    < 172800 => 'yesterday',
    _ => '${elapsed ~/ 86400} days ago',
  };
}

String eventLabel(String kind) => switch (kind) {
  'highlight.created' => 'Highlights',
  'note.created' => 'Notes',
  'book.finished' => 'Finished books',
  'chapter.completed' => 'Completed chapters',
  'quiz.completed' => 'Finished quizzes',
  'book.added' => 'New books in your library',
  _ => kind,
};

String deliverySummary(Json row) {
  final last = row['last'] as Json?;
  final status = switch (last?['state']) {
    null => 'Nothing sent yet',
    'delivered' => 'Sent ${ago(last!['at'] as int)}',
    'skipped' => 'Skipped ${ago(last!['at'] as int)}',
    'retrying' => 'Trying again soon',
    _ => 'Stopped ${ago(last!['at'] as int)}',
  };
  return [
    switch (row['target']) {
      'markdown' => 'Markdown folder',
      'webhook' => 'Webhook',
      'readwise' => 'Readwise',
      _ => 'Plugin',
    },
    [for (final kind in row['events'] as List) eventLabel(kind as String)]
        .join(', '),
    status,
    if ((row['waiting'] as int? ?? 0) > 0) '${row['waiting']} waiting',
  ].join(' · ');
}
