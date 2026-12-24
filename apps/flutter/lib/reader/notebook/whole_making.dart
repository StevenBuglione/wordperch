import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../data/api.dart';
import '../../data/notebook/page_writer.dart' show freshId;
import '../../domain/task_state.dart';
import '../library_session.dart';

class WholeMaking extends ChangeNotifier {
  WholeMaking(this.session, this.book) {
    session.activity?.addListener(_heard);
  }
  final LibrarySession session;
  final String book;
  String? _task, trouble;
  Completer<bool>? _done;
  bool _asking = false, _closed = false;

  bool get offered => session.pages.lastJournal(book)?.canMakeOnePage ?? false;
  bool get running => _asking || _done != null;

  Future<void> look() async {
    try {
      await session.pages.journal(book);
      if (!_closed) notifyListeners();
    } on ApiFailure catch (_) {}
  }

  Future<bool> make() async {
    if (running) return true;
    trouble = null;
    _asking = true;
    notifyListeners();
    try {
      final task = await session.pages.remote.onePage(book, freshId());
      _task = task['id'] as String;
      _done = Completer<bool>();
      if (!taskRunning(task)) _finish(task);
    } on ApiFailure catch (_) {
      return false;
    } finally {
      _asking = false;
      if (!_closed) notifyListeners();
    }
    _heard();
    return await _done?.future ?? trouble == null;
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
    if (!made) trouble = (task['error'] as Json?)?['message'] as String?;
    done?.complete(made || task['status'] == 'cancelled');
    if (!_closed) notifyListeners();
  }

  @override
  void dispose() {
    _closed = true;
    session.activity?.removeListener(_heard);
    if (_done case final waiting? when !waiting.isCompleted) {
      waiting.complete(true);
    }
    super.dispose();
  }
}
