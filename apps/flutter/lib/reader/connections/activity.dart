import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/reader_automations.dart';
import '../i18n/language.dart';
import '../i18n/moments.dart';

typedef ChangeAutomation =
    Future<void> Function(Future<AutomationSummary> Function());

String activityDate(BuildContext context, int seconds) =>
    dayAndTime(context, DateTime.fromMillisecondsSinceEpoch(seconds * 1000));

String ago(ReaderStrings w, int seconds, {int? now}) {
  final elapsed =
      (now ?? DateTime.now().millisecondsSinceEpoch ~/ 1000) - seconds;
  return switch (elapsed) {
    < 60 => w.settingsUsedNow,
    < 3600 => w.settingsUsedMinutes(elapsed ~/ 60),
    < 86400 => w.settingsUsedHours(elapsed ~/ 3600),
    < 172800 => w.settingsUsedYesterday,
    _ => w.settingsUsedDays(elapsed ~/ 86400),
  };
}

String eventLabel(ReaderStrings w, String kind) => switch (kind) {
  'highlight.created' => w.settingsHighlights,
  'note.created' => w.settingsNotes,
  'book.finished' => w.settingsEventFinished,
  'chapter.completed' => w.settingsEventChapters,
  'quiz.completed' => w.settingsEventQuizzes,
  'book.added' => w.settingsEventAdded,
  _ => kind,
};

String deliverySummary(ReaderStrings w, Json row) {
  final last = row['last'] as Json?;
  final status = switch (last?['state']) {
    null => w.settingsNothingSent,
    'delivered' => w.settingsSentAgo(ago(w, last!['at'] as int)),
    'skipped' => w.settingsSkippedAgo(ago(w, last!['at'] as int)),
    'retrying' => w.settingsRetryingSoon,
    _ => w.settingsStoppedAgo(ago(w, last!['at'] as int)),
  };
  return [
    switch (row['target']) {
      'markdown' => w.settingsTargetMarkdown,
      'webhook' => w.settingsTargetWebhook,
      'readwise' => 'Readwise',
      _ => w.settingsTargetPlugin,
    },
    [
      for (final kind in row['events'] as List) eventLabel(w, kind as String),
    ].join(', '),
    status,
    if ((row['waiting'] as int? ?? 0) > 0)
      w.settingsAutomationWaiting(row['waiting']),
  ].join(' · ');
}
