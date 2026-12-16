import 'dart:async';
import 'package:flutter/foundation.dart';
import '../data/api.dart';
import 'reading_session.dart';

/// Paired TVs report visible state, never credentials or passage text.
/// Commands are returned once by the server on this same transport.
class TvLink {
  TvLink(this.api, this.open);
  final Api api;
  final Future<void> Function(String id) open;
  final clock = Stopwatch()..start();
  Duration? _sent;
  Json? _last;
  bool _disposed = false, _busy = false;
  Timer? _timer;
  ReadingSession? current;
  bool Function()? visible;
  void start() {
    if (!api.isDisplay || _timer != null) return;
    unawaited(report());
    _timer = Timer.periodic(const Duration(milliseconds: 250), (_) => report());
  }

  void dispose() {
    _disposed = true;
    _timer?.cancel();
    current = null;
    visible = null;
  }

  void attach(ReadingSession next, bool Function() active) {
    current = next;
    visible = active;
  }

  void detach(ReadingSession? old) {
    if (current != old) return;
    current = null;
    visible = null;
  }

  Json snapshot() {
    final r = current;
    if (r == null || r.book == null) return {'mode': 'home'};
    final mode = r.focus
        ? 'focus'
        : r.listening
        ? 'listen'
        : 'pages';
    return {
      'mode': mode,
      'bookId': r.book!.id,
      'editionId': r.edition.id,
      'title': r.book!.title,
      'chapter': 'Chapter ${r.section + 1}',
      'href': r.href,
      'offset': r.offset,
      if (mode != 'pages')
        'playing': r.focus ? r.playing : r.narrating?.call() ?? false,
    };
  }

  Future<void> report() async {
    if (!api.isDisplay || _disposed || _busy) return;
    final state = snapshot();
    final every = Duration(seconds: state['mode'] == 'home' ? 10 : 2);
    if (_sent != null &&
        clock.elapsed - _sent! < every &&
        mapEquals(_last, state)) {
      return;
    }
    _busy = true;
    final target = current;
    try {
      final reply = await api.get(Operation.putDisplayNow, body: state);
      for (final cmd in (reply['commands'] as List? ?? []).cast<Json>()) {
        if (_disposed || current != target) break;
        final action = cmd['action'] as String;
        if (action.startsWith('open:')) {
          final id = action.substring(5);
          if (id.isNotEmpty && target?.book?.id != id) await open(id);
          break;
        }
        if (target == null ||
            visible?.call() != true ||
            target.href != state['href']) {
          continue;
        }
        if (state['mode'] == 'pages' && !target.focus && !target.listening) {
          if (action == 'next' || action == 'previous') {
            target.turnPage?.call(action == 'next');
          }
        } else if (action == 'play' || action == 'pause') {
          final play = action == 'play';
          if (state['mode'] == 'focus' &&
              target.focus &&
              target.playing != play) {
            target.toggle();
          }
          if (state['mode'] == 'listen' && target.listening) {
            target.setNarration?.call(play);
          }
        }
      }
    } on ApiFailure {
      // A stale pairing is handled by the existing session observer.
    } finally {
      _last = state;
      _sent = clock.elapsed;
      _busy = false;
    }
  }
}
