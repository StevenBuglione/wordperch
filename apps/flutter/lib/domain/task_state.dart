import '../data/api.dart';
import '../data/discovery.dart' show items;

bool taskRunning(Json task) =>
    const {'queued', 'running'}.contains(task['status']);

/// Session-local projection of Kotlin AiActivity. Only the most recent 50
/// completed tasks and actively running tasks retain transient output.
class TaskState {
  final tasks = <String, Json>{};
  final _text = <String, StringBuffer>{};
  String answer(String id) => _text[id]?.toString() ?? '';
  void clear() {
    tasks.clear();
    _text.clear();
  }

  void refresh(Map<String, Json> listed) {
    tasks
      ..clear()
      ..addAll(listed);
    _prune();
  }

  void _prune() {
    final ended = tasks.values.where((t) => !taskRunning(t)).toList()
      ..sort(
        (a, b) => (b['startedAt'] as int).compareTo(a['startedAt'] as int),
      );
    for (final old in ended.skip(50)) {
      tasks.remove(old['id']);
    }
    _text.removeWhere((id, _) => !tasks.containsKey(id));
  }

  bool _valid(Json t) =>
      t['id'] is String && t['startedAt'] is int && t['status'] is String;
  bool apply(Json e) {
    final id = e['id'];
    switch (e['type']) {
      case 'snapshot':
        final rows = items(e, 'tasks');
        if (!rows.every(_valid)) return false;
        tasks.removeWhere((_, t) => taskRunning(t));
        for (final t in rows) {
          tasks[t['id'] as String] = t;
        }
      case 'task':
        final task = e['task'];
        if (task is! Json || !_valid(task)) return false;
        tasks[task['id'] as String] = task;
      case 'step':
        final step = e['step'];
        final task = tasks[id];
        if (task == null ||
            id is! String ||
            step is! Json ||
            step['label'] is! String ||
            step['at'] is! int) {
          return false;
        }
        final steps = items(task, 'steps');
        final last = steps.lastOrNull;
        if (last != null &&
            last['kind'] == step['kind'] &&
            last['label'] == step['label'] &&
            last['endedAt'] == null) {
          return false;
        }
        tasks[id] = {
          ...task,
          'steps': <Json>[
            for (final old in steps)
              if (old['endedAt'] == null)
                {...old, 'endedAt': step['at']}
              else
                old,
            step,
          ],
        };
      case 'text':
        final fragment = e['delta'];
        if (id is! String || fragment is! String || !tasks.containsKey(id)) {
          return false;
        }
        (_text[id] ??= StringBuffer()).write(fragment);
        return true;
      default:
        return false;
    }
    _prune();
    return true;
  }
}
