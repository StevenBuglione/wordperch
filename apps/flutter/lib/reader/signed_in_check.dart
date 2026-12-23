import 'dart:async';

import '../data/catalog.dart';

class SignedInCheck {
  SignedInCheck(this.reader, {required this.ask, required this.left});
  final ReaderIdentity reader;
  final Future<ReaderIdentity?> Function() ask;
  final void Function(ReaderIdentity? now) left;

  static const quiet = Duration(seconds: 30);
  bool _asking = false, _again = false, _closed = false;
  Timer? _resting;

  void refused() {
    if (_closed || _asking) return;
    if (_resting != null) {
      _again = true;
      return;
    }
    unawaited(_look());
  }

  Future<void> _look() async {
    _asking = true;
    final ReaderIdentity? now;
    try {
      now = await ask();
    } on Object catch (_) {
      _rest();
      return;
    }
    if (_closed) return;
    if (now?.id == reader.id) return _rest();
    close();
    left(now);
  }

  void _rest() {
    _asking = false;
    if (_closed) return;
    _resting = Timer(quiet, () {
      _resting = null;
      if (!_again) return;
      _again = false;
      unawaited(_look());
    });
  }

  void close() {
    _closed = true;
    _resting?.cancel();
    _resting = null;
  }
}
