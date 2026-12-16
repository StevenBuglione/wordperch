import 'dart:async';
import 'package:flutter/foundation.dart';
import 'package:uuid/uuid.dart';
import 'api.dart';

/// A single, foreground-only practice request. The server selects the
/// fictional sample. A paired display may only submit the operation ID.
class CompanionPractice extends ChangeNotifier {
  CompanionPractice(this.api, this.reader);
  final Api api;
  final String reader;
  String get target => api.isDisplay ? 'TV' : 'Reader';
  String? _operation;
  String? _code;
  String? _answer;
  String _status = 'idle';
  String get status => _status;
  String? get code => waiting && _status != 'claimed' ? _code : null;
  String? get answer => _status == 'completed' ? _answer : null;
  bool get waiting => _operation != null;
  Timer? _deadline, _next;

  void start() {
    if (_status != 'idle') return;
    final id = const Uuid().v4();
    _operation = id;
    _status = 'contacting';
    _deadline = Timer(const Duration(seconds: 95), _failed);
    unawaited(_update(id, start: true));
    notifyListeners();
  }

  Future<void> _update(String id, {bool start = false}) async {
    try {
      final result = await api.get(
        start
            ? Operation.readerCompanionRequest
            : Operation.readerCompanionStatus,
        reader: reader,
        path: start ? const {} : {'id': id},
        body: start ? {'operation': id} : null,
      );
      if (_operation != id) return;
      final next = result['code'];
      if (result['operation'] != id ||
          result['target'] != target ||
          next is! String ||
          !RegExp(r'^[0-9]{6}$').hasMatch(next) ||
          (_code != null && _code != next)) {
        _failed();
        return;
      }
      _code = next;
      _status = result['status'] as String? ?? 'waiting';
      if (const {'waiting', 'pending', 'claimed'}.contains(_status)) {
        _next = Timer(const Duration(milliseconds: 1800), () => _update(id));
      } else {
        if (_status == 'completed') _answer = result['answer'] as String?;
        _deadline?.cancel();
        _operation = null;
      }
      notifyListeners();
    } on Object {
      if (_operation == id) _failed();
    }
  }

  void _failed() {
    _stop();
    _status = 'failed';
    notifyListeners();
  }

  Future<void> _cancel(String id) async {
    try {
      await api.call(
        Operation.readerCompanionCancel,
        reader: reader,
        path: {'id': id},
        requestTimeout: const Duration(seconds: 3),
      );
    } on Object {
      // A lost response must never trigger a second request.
    }
  }

  void _stop() {
    final id = _operation;
    _operation = null;
    _deadline?.cancel();
    _next?.cancel();
    if (id != null) unawaited(_cancel(id));
  }

  @override
  void dispose() {
    _stop();
    super.dispose();
  }
}
