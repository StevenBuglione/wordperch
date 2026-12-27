import 'chat_history.dart';
import 'wire_values.dart';

List<Json> keptPictures(Json message) => [
  for (final page in parts(message, 'moments')) ...items(page, 'items'),
  for (final card in parts(message, 'card'))
    if (card case {'kind': 'picture', 'data': final Map<dynamic, dynamic> data})
      data.cast<String, dynamic>(),
];

Iterable<Json> parts(Json message, String type) =>
    items(message, 'parts').where((p) => p['type'] == type);
String bodyText(Json message) => parts(message, 'text')
    .map((p) => p['text'])
    .whereType<String>()
    .join(message['role'] == 'reader' ? '\n' : '\n\n');
String copiedText(Json message) => items(message, 'parts')
    .map(
      (part) => switch (part) {
        {'type': 'text', 'text': final String text} => text,
        {
          'type': 'card',
          'kind': 'picture' || 'helper-change',
          'data': {'plain': final String plain},
        } =>
          plain,
        _ => '',
      },
    )
    .where((words) => words.trim().isNotEmpty)
    .join('\n\n');
List<String> suggestions(Json message) =>
    (parts(message, 'followups').firstOrNull?['items'] as List? ?? const [])
        .whereType<String>()
        .take(3)
        .toList();
String? questionBefore(List<Json> turns, int index) {
  if (index <= 0 || turns[index - 1]['role'] != 'reader') return null;
  return parts(turns[index - 1], 'text').firstOrNull?['text'] as String?;
}

String _count(int count, String singular) =>
    '$count $singular${count == 1 ? '' : 's'}';
String sentLine(Json sent, {bool short = false}) {
  final p = sent['passages'] as int? ?? 0;
  final n = sent['notes'] as int? ?? 0;
  final count = short && p > 0 && n > 0
      ? _count(p + n, 'item')
      : [
          if (p > 0) _count(p, 'passage'),
          if (n > 0) _count(n, 'note'),
          if (p + n == 0) 'Your question',
        ].join(' and ');
  return '$count sent to ${sent['destination']}';
}

String answerLine(Json message, Json? task, {bool short = false}) {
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
        'free model'
      else ...[
        provider['model'] ?? provider['label'],
        provider['account'],
      ],
    ],
    if (ms != null) elapsedTime(ms),
    if (sent != null) sentLine(sent, short: short),
  ].whereType<String>().join(' · ');
}

String? lookedUp(Json message) {
  final done = parts(message, 'tool_call').where((c) => c['state'] == 'done');
  int uses(String tool) => done.where((c) => c['tool'] == tool).length;
  final recap = done.where((c) => c['tool'] == 'recap').lastOrNull;
  final span = recap?['result'];
  final searches = uses('search_book');
  final chapters = uses('get_chapter');
  final all = [
    if (span is String && span.isNotEmpty)
      'read ${span.replaceFirst('Chapter', 'chapter')}',
    if (searches > 0)
      searches == 1 ? 'searched the book' : 'searched the book $searches times',
    if (chapters > 0) 'opened ${_count(chapters, 'chapter')}',
    if (uses('list_chapters') > 0) 'checked the contents',
    if (uses('xray') > 0) 'used X-Ray',
    if (uses('list_notes') > 0) 'checked your notes',
    if (uses('search_library') > 0) 'searched your library',
    if (uses('read_conversation') > 0) 'reread this chat',
    if (uses('search_chats') + uses('read_chat') + uses('list_chats') > 0)
      'looked in your other chats',
    if (uses('remember') > 0) 'kept something for next time',
  ];
  if (all.isEmpty) return null;
  final line = all.join(', ');
  return '${line[0].toUpperCase()}${line.substring(1)}';
}

String? stepsLine(Json task, int now) {
  final status = task['status'];
  if (status == 'queued') {
    final free = (task['provider'] as Json?)?['free'] == true;
    final line = free ? 'Waiting for the free model' : 'Waiting for its turn';
    final pos = (task['queue'] as Json?)?['position'] as int? ?? 0;
    return pos > 0 ? '$line, $pos ahead' : line;
  }
  final steps = items(task, 'steps');
  final start = task['startedAt'] as int;
  if (status == 'running') {
    final step =
        steps.where((s) => s['endedAt'] == null).lastOrNull ?? steps.lastOrNull;
    return "${step?['label'] ?? 'Starting'} · ${elapsedTime(now - start, running: true)}";
  }
  if (status != 'done') return null;
  final summary =
      task['summary'] ??
      steps
          .where((s) => s['endedAt'] != null && s['label'] != 'Writing')
          .lastOrNull?['label'];
  if (summary == null) return null;
  return '$summary · ${elapsedTime((task['finishedAt'] as int? ?? now) - start)}';
}

String? problemText(Json message, Json? task) {
  final problem = parts(message, 'problem').firstOrNull?['message'];
  if (problem is String) return problem;
  if (task == null || bodyText(message).trim().isNotEmpty) return null;
  return switch (task['status']) {
    'stopped' => 'Stopped. Nothing more will be written.',
    'refused' =>
      (task['refusal'] as Json?)?['message'] as String? ?? 'Nothing was sent.',
    'failed' =>
      (task['error'] as Json?)?['message'] as String? ??
          'Couldn’t finish the answer.',
    _ => null,
  };
}
