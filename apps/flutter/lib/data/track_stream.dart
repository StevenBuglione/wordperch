import 'dart:async';
import 'dart:math' as math;
import 'dart:typed_data';

import 'api.dart';
import 'music_shelf.dart';

typedef LoadPart = Future<TrackPart> Function(int from, int to);

class TrackStream {
  TrackStream(
    this._load, {
    this.piece = 256 * 1024,
    this.ahead = 3 * 1024 * 1024,
    this.kept = 24 * 1024 * 1024,
  });
  final LoadPart _load;
  final int piece, ahead, kept;
  static const _waits = [1, 2, 4, 8, 15];

  final _pieces = <int, Uint8List>{};
  final _coming = <int, Future<Uint8List>>{};
  final _closing = Completer<void>();
  void Function(bool waiting)? onWaiting;
  int length = 0;
  String type = '';
  String? _tag;
  int _reading = 0, _late = 0;
  bool _following = false;

  bool get closed => _closing.isCompleted;

  Future<void> open() async {
    await _piece(0);
  }

  Future<Uint8List> read(int from, int count) async {
    final end = math.min(from + count, length);
    if (from < 0 || from >= end) return Uint8List(0);
    final first = from ~/ piece;
    _reading = first;
    final held = await _piece(first);
    final start = from - first * piece;
    unawaited(_follow());
    return Uint8List.sublistView(
      held,
      start,
      math.min(held.length, end - first * piece),
    );
  }

  Future<Uint8List> _piece(int index) {
    final held = _pieces.remove(index);
    if (held != null) return Future.value(_pieces[index] = held);
    return _coming[index] ??= _fetch(index).whenComplete(() {
      final _ = _coming.remove(index);
    });
  }

  Future<Uint8List> _fetch(int index) async {
    final from = index * piece;
    var tries = 0, late = false;
    try {
      while (true) {
        if (closed) throw const ApiFailure(0, 'cancelled');
        try {
          final part = await _load(from, from + piece - 1);
          if (closed) throw const ApiFailure(0, 'cancelled');
          _check(part, from);
          _keep(index, part.bytes);
          return part.bytes;
        } on ApiFailure catch (failure) {
          if (closed || !_passing(failure)) rethrow;
          if (!late) {
            late = true;
            if (_late++ == 0) onWaiting?.call(true);
          }
          await Future.any([
            Future<void>.delayed(
              Duration(seconds: _waits[math.min(tries++, _waits.length - 1)]),
            ),
            _closing.future,
          ]);
        }
      }
    } finally {
      if (late && --_late == 0 && !closed) onWaiting?.call(false);
    }
  }

  bool _passing(ApiFailure failure) =>
      failure.code != 'invalid_response' &&
      failure.code != 'music_failed' &&
      (failure.unavailable || failure.status == 429);

  void _check(TrackPart part, int from) {
    if (length == 0) {
      length = part.length;
      type = part.type;
      _tag = part.tag;
    }
    final whole = math.min(piece, part.length - from);
    if (part.length != length || part.tag != _tag) {
      throw const ApiFailure(409, 'music_changed');
    }
    if (part.bytes.length != whole) {
      throw const ApiFailure(0, 'network');
    }
  }

  void _keep(int index, Uint8List bytes) {
    _pieces[index] = bytes;
    while (_pieces.length * piece > kept) {
      final _ = _pieces.remove(_pieces.keys.first);
    }
  }

  Future<void> _follow() async {
    if (_following) return;
    _following = true;
    try {
      while (!closed) {
        final last = (length - 1) ~/ piece;
        final most = math.min(last, _reading + ahead ~/ piece);
        final next = [
          for (var i = _reading; i <= most; i++)
            if (!_pieces.containsKey(i)) i,
        ].firstOrNull;
        if (next == null) return;
        await _piece(next);
      }
    } on ApiFailure catch (_) {
    } finally {
      _following = false;
    }
  }

  void close() {
    if (closed) return;
    _closing.complete();
    onWaiting = null;
    _pieces.clear();
  }
}
