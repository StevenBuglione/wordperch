import '../../data/api.dart' show Json;
import '../../data/task_feed.dart';
import '../../domain/thinking.dart';
import '../i18n/language.dart';
import 'words.dart';

extension ThinkingInOneLine on ReaderStrings {
  String workingOn(TaskFeed? feed, String? id) {
    final task = feed?.state.tasks[id];
    if (feed == null || id == null || task == null) return couchThinking;
    if (task['status'] == 'queued') return _queued(task);
    final step = feed.state
        .thinking(id)
        .steps
        .where((step) => step.state == LookState.running)
        .lastOrNull;
    return step == null ? couchThinking : doing(step);
  }

  String _queued(Json task) {
    final free = (task['provider'] as Json?)?['free'] == true;
    final line = free ? thinkingQueuedFree : thinkingQueued;
    final ahead = (task['queue'] as Json?)?['position'] as int? ?? 0;
    return ahead > 0 ? thinkingAhead(line, ahead) : line;
  }
}
