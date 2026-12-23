import 'thinking.dart';
import 'wire_values.dart';

bool taskRunning(Json task) =>
    const {'queued', 'running'}.contains(task['status']);

class TaskState {
  TaskState({int Function()? now})
    : _now = now ?? (() => DateTime.now().millisecondsSinceEpoch);
  final int Function() _now;
  final tasks = <String, Json>{};
  final _text = <String, StringBuffer>{};
  final _thinking = <String, ThinkingLog>{};
  final _torn = <String>{};
  String answer(String id) => _text[id]?.toString() ?? '';
  Thinking thinking(String id) {
    final log = _thinking[id];
    final state = answer(id).isEmpty
        ? ThinkingState.working
        : ThinkingState.answering;
    return log?.read(state) ?? Thinking(const [], state: state);
  }

  void clear() {
    tasks.clear();
    _text.clear();
    _thinking.clear();
    _torn.clear();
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
    _thinking.removeWhere((id, _) => !tasks.containsKey(id));
    _torn.removeWhere((id) => !tasks.containsKey(id));
  }

  void _missed(Json task) {
    if (task['status'] != 'running') return;
    if (!items(task, 'steps').any((step) => step['kind'] == 'writing')) return;
    final id = task['id'] as String;
    _torn.add(id);
    (_thinking[id] ??= ThinkingLog()).interrupted();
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
          _missed(t);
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
        _thinking[id]?.answered(_now());
        if (_torn.contains(id)) return false;
        (_text[id] ??= StringBuffer()).write(fragment);
        return true;
      case 'reasoning':
        final fragment = e['delta'];
        if (id is! String || fragment is! String || !tasks.containsKey(id)) {
          return false;
        }
        (_thinking[id] ??= ThinkingLog()).thought(
          fragment,
          summary: e['source'] == 'summary',
          at: _now(),
        );
        return true;
      case 'tool':
        final call = e['call'];
        if (id is! String || call is! Json || !tasks.containsKey(id)) {
          return false;
        }
        (_thinking[id] ??= ThinkingLog()).step(call);
        return true;
      default:
        return false;
    }
    _prune();
    return true;
  }
}
