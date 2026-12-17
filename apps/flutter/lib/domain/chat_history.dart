import '../data/api.dart';

String modeName(String value) => switch (value) {
  'xray' => 'X-Ray',
  '' => 'Ask',
  _ => value[0].toUpperCase() + value.substring(1),
};

String elapsedTime(int millis, {bool running = false}) {
  final seconds = millis < 0 ? 0 : millis ~/ 1000;
  if (!running && seconds < 60) return '$seconds s';
  return '${seconds ~/ 60}:${(seconds % 60).toString().padLeft(2, '0')}';
}

class ChatSummary {
  ChatSummary(Json v)
    : id = v['id'] as String,
      title = v['title'] as String,
      mode = v['mode'] as String,
      updated = v['updatedAt'] as int,
      pinned = v['pinned'] == true,
      book = v['bookTitle'] as String?,
      preview = v['preview'] as String?,
      live = v['liveTask'] as String?;
  final String id, title, mode;
  final String? book, preview, live;
  final int updated;
  final bool pinned;
  String line(Json? task, int now) {
    final feature = modeName(mode);
    if (task?['status'] == 'queued') return '$feature · waiting';
    final start = task?['startedAt'];
    if (task?['status'] == 'running' && start is int) {
      return '$feature · writing ${elapsedTime(now - start, running: true)}';
    }
    return preview ?? feature;
  }
}

/// Match the epoch-day boundaries in Chats.kt even across device time zones.
Map<String, List<ChatSummary>> chatGroups(Iterable<Json> rows, int now) {
  const day = 86400000;
  final today = now - now % day;
  final ordered =
      rows.where((v) => v['archived'] != true).map(ChatSummary.new).toList()
        ..sort(
          (a, b) => a.pinned != b.pinned
              ? (a.pinned ? -1 : 1)
              : b.updated.compareTo(a.updated),
        );
  final result = <String, List<ChatSummary>>{};
  for (final thread in ordered) {
    final at = thread.updated;
    final label = thread.pinned
        ? 'Pinned'
        : at >= today
        ? 'Today'
        : at >= today - day
        ? 'Yesterday'
        : at >= today - 6 * day
        ? 'This week'
        : 'Earlier';
    (result[label] ??= []).add(thread);
  }
  return result;
}
