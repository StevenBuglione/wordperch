import '../domain/activity.dart';
import 'dart:async';
import 'package:flutter/foundation.dart';
import '../domain/task_state.dart';
import 'api.dart';
import 'api/calls.g.dart';
import 'conversations.dart';

/// A line that isn't an event the contract describes is skipped, as
/// WordPerchClient does.
bool _skipped(Object? error) =>
    error is ApiFailure &&
    error.status == 502 &&
    error.code == 'invalid_response';

/// A single reader or paired-display connection. The server pings the stream
/// while idle. A disconnect only retries reads, never a question or action.
class TaskFeed extends ChangeNotifier {
  TaskFeed(this.remote);
  final Conversations remote;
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
    _seen = DateTime.now().millisecondsSinceEpoch;
    notifyListeners();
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
      final jobs = await remote.tasks();
      if (_closed) return;
      state.refresh(jobs);
      notifyListeners();
      final events = ApiCalls(remote.api)
          .followReaderAiTasks(reader: remote.reader, cancellation: cancel)
          .handleError((_) {}, test: _skipped);
      await for (final event in events) {
        if (_closed) return;
        // Pings arrive too: any line shows the connection is alive.
        final e = event.toJson();
        failures = 0;
        final first = !connected;
        connected = true;
        if (first) _events.add({'type': 'connected'});
        if (e['type'] == 'thread' && e['thread'] is Json ||
            e['type'] == 'message' && e['message'] is Json) {
          _events.add(e);
        }
        if (state.apply(e) || first) notifyListeners();
      }
    } on ApiFailure catch (e) {
      terminal = const {401, 403, 404, 405}.contains(e.status);
    } catch (_) {
      // Reconcile with a new snapshot if the network or response was interrupted.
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

  Future<void> cancelTask(String id) async {
    final task = await remote.api.get(
      Operation.cancelReaderAiTask,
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
    _events.close();
    super.dispose();
  }
}
