import 'dart:async';
import 'dart:js_interop';
import 'package:flutter/foundation.dart';

import '../reader/library_session.dart';
import 'bridge.dart';
import 'turn.dart';

enum Phase {
  ready,
  starting,
  listening,
  saving,
  reply,
  speaking,
  complete,
  stopped,
  failed,
}

/// The media host owns audio and account teardown. The reader owns the single
/// disposable bookmark and never exposes an account cookie or a grant to JS.
class VoiceSession extends ChangeNotifier {
  VoiceSession(this.media, LibrarySession session)
    : mode = media.source,
      turn = BookmarkTurn(session.api, session.reader.id, media.book) {
    media.observe(
      ((String state) {
        account = state;
        _refresh();
      }).toJS,
    );
  }

  final MediaBridge media;
  final String mode;
  final BookmarkTurn turn;
  String account = 'available';
  Phase phase = Phase.ready;
  bool spoken = true, saved = false, interrupted = false, withdrawn = false;
  bool reviewing = false,
      retry = false,
      expired = false,
      recovered = false,
      undoReady = false;
  Timer? _expiry, _delay;
  bool _disposed = false;
  Receipt receipt = Receipt.none;
  bool get practice => mode == 'offline';
  bool get connected => account == 'connected';
  bool get idle => phase == Phase.ready;
  bool get settled => account == 'ended' || account == 'unknown';
  bool get active => switch (phase) {
    Phase.starting ||
    Phase.listening ||
    Phase.saving ||
    Phase.reply ||
    Phase.speaking => true,
    _ => false,
  };
  bool get replying =>
      spoken && (phase == Phase.reply || phase == Phase.speaking);
  bool get pending => receipt == Receipt.unconfirmed;
  bool get canReview =>
      settled &&
      !active &&
      !expired &&
      (pending || receipt == Receipt.verified);
  bool get _available =>
      !_disposed &&
      connected &&
      media.eligible &&
      mode == media.source &&
      (practice || mode == 'sample' || mode == 'mic');

  void _refresh() {
    if (_disposed) return;
    if (!canReview || receipt != Receipt.verified) {
      undoReady = false;
      _delay?.cancel();
      _delay = null;
    } else {
      // A second tap on Stop or Check must never remove the new bookmark.
      _delay ??= Timer(const Duration(milliseconds: 600), () {
        undoReady = true;
        notifyListeners();
      });
    }
    notifyListeners();
  }

  void toggle() {
    if (idle && connected) {
      spoken = !spoken;
      _refresh();
    }
  }

  void start() {
    if (!idle || !_available) return;
    phase = Phase.starting;
    _refresh();
    final ok = media.start(
      ((String text) =>
              spoken && phase == Phase.reply && turn.acceptsReply(text))
          .toJS,
      _event.toJS,
      spoken,
    );
    if (!ok) _end(Phase.failed);
  }

  void _event(String event, String command) {
    if (_disposed || !active) return;
    switch ((event, phase)) {
      case ('preparing', Phase.starting):
        unawaited(_prepare());
      case ('listening', Phase.starting):
        phase = Phase.listening;
        _refresh();
      case ('withdraw', Phase.listening):
        withdrawn = turn.withdraw(command);
        _end(withdrawn ? Phase.stopped : Phase.failed);
      case ('bookmark', Phase.listening):
        phase = Phase.saving;
        _expiry = Timer(const Duration(minutes: 2), () {
          expired = true;
          _refresh();
        });
        _refresh();
        unawaited(_save(command));
      case ('silent', Phase.reply) when !spoken && saved:
        _end(Phase.complete);
      case ('speaking', Phase.reply) when spoken:
        phase = Phase.speaking;
        _refresh();
      case ('complete', Phase.speaking):
        _end(Phase.complete);
      case ('failed', _):
        _end(Phase.failed);
    }
  }

  Future<void> _prepare() async {
    try {
      if (_available &&
          await turn.prepare() &&
          _available &&
          phase == Phase.starting) {
        media.permitted();
        return;
      }
    } catch (_) {
      /* Stop before permitting audio. */
    }
    if (!_disposed && phase == Phase.starting) _end(Phase.failed);
  }

  Future<void> _save(String command) async {
    try {
      if (_available && await turn.save(command)) {
        if (_disposed || phase != Phase.saving) return;
        saved = true;
        phase = Phase.reply;
        _refresh();
        media.saved();
        return;
      }
    } catch (_) {
      /* Keep a recoverable receipt after a lost response. */
    }
    if (!_disposed && phase == Phase.saving) _end(Phase.failed);
  }

  Future<void> review(Receipt expected) async {
    if (_disposed ||
        !canReview ||
        reviewing ||
        receipt != expected ||
        (!pending && !undoReady)) {
      return;
    }
    reviewing = true;
    _refresh();
    try {
      if (pending) {
        await turn.checkSaved();
      } else {
        await turn.undo();
      }
    } catch (_) {
      /* Never replay an ambiguous removal. */
    }
    if (_disposed) return;
    receipt = turn.receipt;
    saved = receipt == Receipt.verified;
    recovered = saved && expected == Receipt.unconfirmed;
    retry = pending;
    reviewing = false;
    _refresh();
  }

  void _closeTurn() {
    turn.stop();
    receipt = turn.receipt;
    unawaited(turn.cancelPending());
  }

  void _end(Phase next) {
    phase = next;
    media.close();
    _closeTurn();
    _refresh();
  }

  void stop() {
    interrupted = saved;
    _end(Phase.stopped);
  }

  @override
  void dispose() {
    _disposed = true;
    _expiry?.cancel();
    _delay?.cancel();
    media.detach();
    _closeTurn();
    super.dispose();
  }
}
