import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../data/api.dart' show ApiFailure;
import '../../data/voice_receipts.dart';
import '../../data/voice_wire.dart';
import '../../domain/voice_deed.dart';
import 'reader_hands.dart';

export '../../domain/voice_deed.dart';

class VoiceDeeds extends ChangeNotifier {
  VoiceDeeds(
    this.hands,
    this.receipts, {
    this.until,
    this.able = can,
    this.contents,
  });
  final VoidCallback? contents;
  final List<String> able;
  final ReaderHands hands;
  final VoiceReceipts receipts;
  final int? until;

  static const can = [
    'pause',
    'continue',
    'back',
    'forward',
    'chapter',
    'return',
    'bookmark',
    'note',
    'undo',
  ];

  VoiceDeed? latest;
  ReaderPlace? wayBack;
  ReaderPlace? _told;
  void Function(VoiceClientMessage)? _send;
  Timer? _watch;
  bool _moving = false;
  final _left = <String, ReaderPlace>{};
  Future<void> _work = Future.value();
  Future<void> settled = Future.value();
  VoidCallback? onPlaying;
  VoidCallback? _quiet;
  bool readsOn = false;

  void attach(
    void Function(VoiceClientMessage) send,
    ReaderPlace opened, {
    VoidCallback? quiet,
  }) {
    _send = send;
    _quiet = quiet;
    _told = opened;
    _watch?.cancel();
    _watch = Timer.periodic(const Duration(seconds: 1), (_) => _follow());
    _follow();
  }

  void detach() {
    if (_send == null) return;
    _send = _quiet = null;
    _watch?.cancel();
    unawaited(hands.refreshMarks());
    final deed = latest;
    if (deed == null) return;
    _show(deed.afterLosingTheTalk());
    if (deed.awaitsReceipt) settled = _check(deed);
  }

  void _follow() {
    final place = hands.place;
    if (_moving || place == _told) return;
    _told = place;
    _send?.call(VoiceAt(href: place.href, offset: place.offset));
  }

  void heardMore() => _show(latest?.afterMoreWords());

  void _show(VoiceDeed? deed) {
    if (latest == deed) return;
    latest = deed;
    notifyListeners();
  }

  void asked(VoiceQuestion question) => _show(
    VoiceDeed(
      DeedState.asks,
      id: question.id,
      action: question.action,
      words: question.words,
      quote: question.quote,
      ahead: question.ahead ?? false,
      chapter: switch (question.action) {
        'chapter' || 'back' || 'forward' || 'return' => hands.chapterAt((
          href: question.place.href,
          offset: question.place.offset,
        )),
        _ => null,
      },
    ),
  );

  void unclear(VoiceUnclear message) =>
      _show(VoiceDeed.unclear(message.reason));

  void became(VoiceOutcome outcome) {
    final deed = VoiceDeed.outcome(
      id: outcome.id,
      action: outcome.action,
      state: outcome.state,
      reason: outcome.reason,
      undo: outcome.undo,
      chapter: outcome.place == null ? null : hands.chapter,
    );
    final left = _left.remove(deed.id);
    if (deed.moved && left != null) wayBack = left;
    if (deed.changedMarks) unawaited(hands.refreshMarks());
    _show(deed);
    if (deed.state == DeedState.done && outcome.playing == true) {
      readsOn = true;
      onPlaying?.call();
    }
  }

  Future<void> perform(VoiceAction action, {required bool wanted}) =>
      _work = _work.then((_) => _perform(action, wanted: wanted));

  Future<void> _perform(VoiceAction action, {required bool wanted}) async {
    final id = action.id;
    if (id == null) return;
    final send = _send;
    if (send == null) return;
    var done = false;
    if (wanted) {
      _left[id] = hands.place;
      _moving = true;
      try {
        done = await _carryOut(action);
      } on Object catch (_) {
        done = false;
      } finally {
        _moving = false;
      }
    }
    if (send != _send) return;
    final place = hands.place;
    _told = place;
    send(
      VoicePerformed(
        id: id,
        done: done,
        href: place.href,
        offset: place.offset,
        playing: hands.playing,
      ),
    );
  }

  Future<bool> _carryOut(VoiceAction action) async {
    switch (action.action) {
      case 'pause':
        hands.pause();
        return true;
      case 'continue':
        return _readAloud();
    }
    final to = action.place;
    if (to == null) return false;
    final resume = hands.playing || action.play == true;
    if (!await hands.go((href: to.href, offset: to.offset))) return false;
    if (resume) await _readAloud();
    return true;
  }

  Future<bool> _readAloud() {
    _quiet?.call();
    return hands.play();
  }

  VoidCallback? get chapterList =>
      latest?.lacksNumbers == true ? contents : null;

  void answer({required bool yes}) {
    final deed = latest;
    if (deed == null || !deed.asks) return;
    _send?.call(VoiceConfirm(id: deed.id, yes: yes));
    _show(yes ? deed.as(DeedState.saving) : null);
  }

  Future<void> _check(VoiceDeed deed) async {
    try {
      final receipt = await receipts.find(deed.id);
      if (latest?.id != deed.id) return;
      _show(
        receipt == null
            ? deed.as(DeedState.failed)
            : deed.as(
                receipt.undone ? DeedState.undone : DeedState.saved,
                undo: receipt.undoable,
              ),
      );
      if (receipt != null) await hands.refreshMarks();
    } on Object catch (_) {
      if (latest?.id == deed.id) _show(deed.as(DeedState.unknown));
    }
  }

  Future<void> checkAgain() async {
    final deed = latest;
    if (deed?.state == DeedState.unknown) await _check(deed!);
  }

  Future<void> undo() async {
    final deed = latest;
    if (deed == null || !deed.undoable) return;
    _show(deed.as(DeedState.saving));
    try {
      await receipts.undo(deed.id);
      _show(deed.as(DeedState.undone));
      await hands.refreshMarks();
    } on ApiFailure catch (failure) {
      _show(
        failure.unavailable
            ? deed
            : deed.as(DeedState.failed, reason: failure.code),
      );
    }
  }

  Future<void> goBack() async {
    final to = wayBack;
    if (to == null) return;
    hands.pause();
    _moving = true;
    var there = false;
    try {
      there = await hands.go(to);
    } on Object catch (_) {
      there = false;
    } finally {
      _moving = false;
    }
    _follow();
    if (!there) return;
    wayBack = null;
    _show(VoiceDeed(DeedState.done, action: 'return', chapter: hands.chapter));
  }
}
