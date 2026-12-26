import 'dart:async';

import 'package:flutter/foundation.dart';

import '../domain/activity.dart';
import '../domain/task_state.dart';
import 'api.dart';
import 'api/calls.g.dart';
import 'conversations.dart';
import 'native_settings.dart'
    if (dart.library.js_interop) 'web_settings.dart'
    as store;

bool _skipped(Object? error) =>
    error is ApiFailure &&
    error.status == 502 &&
    error.code == 'invalid_response';

class SeenActivity {
  const SeenActivity({this.read = store.read, this.write = store.write});
  static const key = 'ai.seen';
  final Future<Map<String, String>> Function(List<String>) read;
  final Future<void> Function(Map<String, String?>) write;

  Future<int> recall() async {
    try {
      return int.tryParse((await read([key]))[key] ?? '') ?? 0;
    } on Object catch (_) {
      return 0;
    }
  }

  Future<void> keep(int time) async {
    try {
      await write({key: '$time'});
    } on Object catch (_) {}
  }
}

class TaskFeed extends ChangeNotifier {
  TaskFeed(this.remote, {this.memory, this.changed});
  final void Function(String mark)? changed;
  final Conversations remote;
  final SeenActivity? memory;
  final state = TaskState();
  final _events = StreamController<Json>.broadcast(sync: true);
  Stream<Json> get conversation => _events.stream;
  Completer<void>? _abort;
  Timer? _retry;
  bool _closed = false;
  int _seen = 0;
  ActivityList get activity => ActivityList(state.tasks.values, _seen);
  void markSeen() {
    if (_closed) return;
    final latest = activity.latest;
    if (latest <= _seen) return;
    _seen = latest;
    unawaited(memory?.keep(latest));
    notifyListeners();
  }

  late final Future<void> _recalled = _recall();
  Future<void> _recall() async {
    final time = await memory?.recall() ?? 0;
    if (time > _seen) _seen = time;
  }

  bool connected = false;
  int failures = 0;
  void start() {
    if (!_closed && _abort == null && _retry == null) unawaited(_connect());
  }

  Future<void> _connect() async {
    final cancel = Completer<void>();
    _abort = cancel;
    bool terminal = false;
    try {
      await _recalled;
      final jobs = await remote.tasks();
      if (_closed) return;
      state.refresh(jobs);
      notifyListeners();
      final events = ApiCalls(remote.api)
          .followReaderAiTasks(reader: remote.reader, cancellation: cancel)
          .handleError((_) {}, test: _skipped);
      await for (final event in events) {
        if (_closed) return;
        final e = event.toJson();
        failures = 0;
        final first = !connected;
        connected = true;
        if (first) _events.add({'type': 'connected'});
        if (event.mark case final mark?) changed?.call(mark);
        if (e['type'] == 'thread' && e['thread'] is Json ||
            e['type'] == 'message' && e['message'] is Json ||
            e['type'] == 'space' && e['book'] is String ||
            e['type'] == 'notebook' && e['page'] is String) {
          _events.add(e);
        }
        if (state.apply(e) || first) notifyListeners();
      }
    } on ApiFailure catch (e) {
      terminal = const {401, 403, 404, 405}.contains(e.status);
    } on Object catch (_) {
    } finally {
      if (!cancel.isCompleted) cancel.complete();
      _abort = null;
      connected = false;
      if (!_closed) {
        if (terminal) {
          state.clear();
        } else {
          final seconds = failures >= 5 ? 30 : 1 << failures;
          failures++;
          _retry = Timer(Duration(seconds: seconds), () {
            _retry = null;
            start();
          });
        }
        notifyListeners();
      }
    }
  }

  Future<void> cancelTask(String id) =>
      _change(Operation.cancelReaderAiTask, id);

  Future<void> retryTask(String id) => _change(Operation.retryReaderAiTask, id);

  Future<void> _change(Operation operation, String id) async {
    final task = await remote.api.get(
      operation,
      path: {'id': id},
      reader: remote.reader,
    );
    if (!_closed && state.apply({'type': 'task', 'task': task})) {
      notifyListeners();
    }
  }

  @override
  void dispose() {
    _closed = true;
    _retry?.cancel();
    final cancel = _abort;
    if (cancel != null && !cancel.isCompleted) cancel.complete();
    state.clear();
    unawaited(_events.close());
    super.dispose();
  }
}
