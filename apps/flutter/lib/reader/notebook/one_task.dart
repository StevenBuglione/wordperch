import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../data/api.dart';
import '../../data/notebook/page_writer.dart' show freshId;
import '../../domain/task_state.dart';
import '../library_session.dart';

const _noAccount = 'ai_model_required';

class OneTask extends ChangeNotifier {
  OneTask(this.session) {
    session.activity?.addListener(_heard);
  }
  final LibrarySession session;
  String? _task, trouble;
  Completer<bool>? _done;
  bool _asking = false, closed = false, needsAccount = false;

  bool get running => _asking || _done != null;

  void tell() {
    if (!closed) notifyListeners();
  }

  Future<bool> run(Future<Json> Function(String operation) start) async {
    if (running) return true;
    trouble = null;
    needsAccount = false;
    _asking = true;
    tell();
    final done = Completer<bool>();
    try {
      final task = await start(freshId());
      _task = task['id'] as String;
      _done = done;
      if (!taskRunning(task)) _finish(task);
    } on ApiFailure catch (failure) {
      needsAccount = failure.code == _noAccount;
      return false;
    } finally {
      _asking = false;
      tell();
    }
    _heard();
    return done.future;
  }

  void _heard() {
    final task = session.activity?.state.tasks[_task];
    if (task != null && _done != null && !taskRunning(task)) _finish(task);
  }

  void _finish(Json task) {
    final done = _done;
    _done = null;
    _task = null;
    final made = task['status'] == 'done';
    if (!made) {
      final error = task['error'] as Json?;
      trouble = error?['message'] as String?;
      needsAccount = error?['code'] == _noAccount;
    }
    done?.complete(made || task['status'] == 'cancelled');
    tell();
  }

  @override
  void dispose() {
    closed = true;
    session.activity?.removeListener(_heard);
    if (_done case final waiting? when !waiting.isCompleted) {
      waiting.complete(true);
    }
    super.dispose();
  }
}
