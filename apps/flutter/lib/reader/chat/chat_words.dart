import '../../domain/chat_answer.dart';
import '../../domain/chat_history.dart';
import '../../domain/chat_models.dart';
import '../../domain/reading_question.dart';
import '../../domain/study_shortcuts.dart';
import '../../domain/wire_values.dart';
import '../i18n/language.dart';
import '../intelligence/model_words.dart';
import '../intelligence/problem_words.dart';
import '../thinking/words.dart';

final _price = RegExp(r'^(\$[\d.,]+) in · (\$[\d.,]+) out per M$');

String priced(ReaderStrings w, String price) => switch (_price.firstMatch(
  price,
)) {
  final found? => w.aiModelPrice(w.figures(found[1]!), w.figures(found[2]!)),
  null => w.figures(price),
};

String modeName(ReaderStrings w, String mode) => switch (mode) {
  '' || 'ask' => w.aiFeatureAsk,
  'xray' => w.aiFeatureXray,
  'explain' => w.aiFeatureExplain,
  'recap' => w.aiFeatureRecap,
  'study' => w.aiFeatureStudy,
  'words' => w.aiFeatureWords,
  'talk' => w.aiFeatureTalk,
  _ => mode[0].toUpperCase() + mode.substring(1),
};

extension ChatGroupWords on ChatGroup {
  String label(ReaderStrings w) => switch (this) {
    ChatGroup.pinned => w.aiGroupPinned,
    ChatGroup.today => w.aiGroupToday,
    ChatGroup.yesterday => w.aiGroupYesterday,
    ChatGroup.thisWeek => w.aiGroupThisWeek,
    ChatGroup.earlier => w.aiGroupEarlier,
  };
}

extension ModelHeadingWords on ModelHeading {
  String label(ReaderStrings w) => switch (this) {
    ModelHeading.favorites => w.aiModelFavorites,
    ModelHeading.recent => w.aiModelRecent,
    ModelHeading.paid => w.aiModelPaidSection,
    ModelHeading.free => w.aiModelFreeSection,
  };
}

extension CatchUpWords on CatchUpAsk {
  String prompt(ReaderStrings w) => switch (this) {
    CatchUpAsk.recap => w.aiAskRecap,
    CatchUpAsk.cast => w.composerSayPeople,
  };
}

extension SavedTargetWords on SavedTarget {
  String label(ReaderStrings w) =>
      recap ? w.notesSavedRecapShortcut : w.notesSavedExplanationShortcut;
}

extension ReadingQuestionWords on ReadingQuestion {
  String? first(ReaderStrings w) => explain ? w.appExplainPassage : prompt;
}

extension ChatSummaryWords on ChatSummary {
  String line(ReaderStrings w, Json? task, int now) {
    final feature = modeName(w, mode);
    if (task?['status'] == 'queued') return w.aiThreadWaiting(feature);
    final start = task?['startedAt'];
    if (task?['status'] == 'running' && start is int) {
      return w.aiThreadWriting(
        feature,
        elapsedTime(now - start, running: true),
      );
    }
    return preview ?? feature;
  }
}

String sentLine(ReaderStrings w, Json sent, {bool short = false}) {
  final passages = sent['passages'] as int? ?? 0;
  final notes = sent['notes'] as int? ?? 0;
  final to = '${sent['destination']}';
  return switch ((passages > 0, notes > 0)) {
    (true, true) when short => w.aiSentItems(
      passages + notes,
      passages + notes,
      to,
    ),
    (true, true) => w.aiSentPassagesAndNotes(
      w.aiCountPassages(passages, passages),
      w.aiCountNotes(notes, notes),
      to,
    ),
    (true, false) => w.aiSentPassages(passages, passages, to),
    (false, true) => w.aiSentNotes(notes, notes, to),
    (false, false) => w.aiSentQuestion(to),
  };
}

String answerLine(
  ReaderStrings w,
  Json message,
  Json? task, {
  bool short = false,
}) {
  final provider = (message['provider'] ?? task?['provider']) as Json?;
  final sent = (message['sent'] ?? task?['sent']) as Json?;
  final start = task?['startedAt'] as int?;
  final end = task?['finishedAt'] as int?;
  final ms =
      message['elapsedMs'] as int? ??
      (start == null || end == null ? null : end - start);
  return [
    if (provider != null) ...[
      if (provider['free'] == true)
        w.aiFreeModel
      else ...[
        if (provider['model'] ?? provider['label'] case final String named)
          modelTitle(w, named),
        provider['account'],
      ],
    ],
    if (ms != null) elapsedTime(ms),
    if (sent != null) sentLine(w, sent, short: short),
  ].whereType<String>().join(' · ');
}

final _chapters = RegExp(r'^Chapter(s?) (.+)$');

String _read(ReaderStrings w, String span) {
  final numbered = _chapters.firstMatch(span);
  if (numbered == null) return w.aiDidRead(span);
  return numbered[1]!.isEmpty
      ? w.aiDidReadChapter(numbered[2])
      : w.aiDidReadChapters(numbered[2]);
}

String? lookedUp(ReaderStrings w, Json message) {
  final done = parts(message, 'tool_call').where((c) => c['state'] == 'done');
  int uses(String tool) => done.where((c) => c['tool'] == tool).length;
  final span = done.where((c) => c['tool'] == 'recap').lastOrNull?['result'];
  final searches = uses('search_book');
  final chapters = uses('get_chapter');
  final all = [
    if (span is String && span.isNotEmpty) _read(w, span),
    if (searches > 0)
      searches == 1 ? w.aiDidSearch : w.aiDidSearchOften(searches),
    if (chapters > 0) w.aiDidOpen(chapters, chapters),
    if (uses('list_chapters') > 0) w.aiDidContents,
    if (uses('xray') > 0) w.aiDidXray,
    if (uses('list_notes') > 0) w.aiDidNotes,
    if (uses('search_library') > 0) w.aiDidLibrary,
    if (uses('read_conversation') > 0) w.aiDidChat,
    if (uses('search_chats') + uses('read_chat') + uses('list_chats') > 0)
      w.aiDidChats,
    if (uses('remember') > 0) w.aiDidKeep,
  ];
  if (all.isEmpty) return null;
  final line = all.join(', ');
  return '${line[0].toUpperCase()}${line.substring(1)}';
}

String _step(ReaderStrings w, String label) => switch (label) {
  'Writing' => w.aiStepWriting,
  'Wrote the answer' => w.aiStepWrote,
  _ => w.said(label),
};

String? stepsLine(ReaderStrings w, Json task, int now) {
  final status = task['status'];
  if (status == 'queued') {
    final free = (task['provider'] as Json?)?['free'] == true;
    final ahead = (task['queue'] as Json?)?['position'] as int? ?? 0;
    return switch ((free, ahead > 0)) {
      (true, true) => w.aiStepsWaitingFreeAhead(ahead, ahead),
      (true, false) => w.aiStepsWaitingFree,
      (false, true) => w.aiStepsWaitingTurnAhead(ahead, ahead),
      (false, false) => w.aiStepsWaitingTurn,
    };
  }
  final steps = items(task, 'steps');
  final start = task['startedAt'] as int;
  if (status == 'running') {
    final step =
        steps.where((s) => s['endedAt'] == null).lastOrNull ?? steps.lastOrNull;
    final spent = elapsedTime(now - start, running: true);
    return switch (step?['label']) {
      final String label => '${_step(w, label)} · $spent',
      _ => w.aiStartingElapsed(spent),
    };
  }
  if (status != 'done') return null;
  final summary =
      task['summary'] ??
      steps
          .where((s) => s['endedAt'] != null && s['label'] != 'Writing')
          .lastOrNull?['label'];
  if (summary is! String) return null;
  final spent = elapsedTime((task['finishedAt'] as int? ?? now) - start);
  return '${_step(w, summary)} · $spent';
}

String? problemText(ReaderStrings w, Json message, Json? task) {
  final problem = parts(message, 'problem').firstOrNull;
  if (problem?['message'] case final String said) {
    return told(w, problem!['code'] as String?, said);
  }
  if (task == null || bodyText(message).trim().isNotEmpty) return null;
  return switch (task['status']) {
    'stopped' => w.aiStoppedNothingMore,
    'refused' => _reason(w, task['refusal']) ?? w.aiThreadUnsent,
    'failed' => _reason(w, task['error']) ?? w.aiThreadUnfinished,
    _ => null,
  };
}

String? _reason(ReaderStrings w, Object? found) => switch (found) {
  {'message': final String said, 'code': final String code} => told(
    w,
    code,
    said,
  ),
  {'message': final String said} => said,
  _ => null,
};
