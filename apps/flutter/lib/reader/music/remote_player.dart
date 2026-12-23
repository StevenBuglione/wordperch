import 'dart:async';

import '../../data/api.dart' show ApiFailure;
import '../../data/music_shelf.dart';
import '../../domain/music.dart';
import 'player.dart';

class RemotePlayer extends MusicPlayer {
  RemotePlayer(super.shelf, super.source);

  static const _second = Duration(seconds: 1);
  static const watchedEvery = 5, usuallyEvery = 30;
  Timer? _clock, _sending;
  int _since = 0, _turn = 0;
  bool _playing = false, _speaking = false, _started = false, watched = false;
  double? _volume;
  String? lost;

  bool _does(MusicAction action) => does(source.can, action);
  bool get started => _started;
  @override
  bool get sounding => _playing;
  @override
  bool get skips => _does(MusicAction.next);
  @override
  bool get seeks => _does(MusicAction.seek) && (length ?? 0) > 0;
  @override
  bool get lowers => _does(MusicAction.volume) && _volume != null;
  @override
  double? get volume => lowers ? _volume : null;

  void watch({required bool on}) {
    watched = on;
    if (on) unawaited(look());
  }

  Future<void> look() async {
    final turn = _turn;
    try {
      final now = await shelf.now(source.id);
      if (turn == _turn && !closed) _took(now);
    } on ApiFailure catch (failure) {
      if (turn == _turn && !closed) _refused(failure);
    }
  }

  void adopt(MusicChoice? choice) {
    opened = choice;
    _started = _playing = true;
    trouble = null;
    unawaited(look());
  }

  void _took(MusicPlaying now) {
    _since = 0;
    waiting = false;
    _playing = now.playing;
    if (now.playing) trouble = null;
    final volume = now.volume;
    if (volume != null && !_speaking && _sending == null) {
      _volume = volume / 100;
    }
    final heard = now.track ?? now.item;
    if (heard?.id != track?.id) {
      track = heard;
      length = heard?.details?.seconds?.toDouble();
      if (heard != null && source.can.metadata) unawaited(_describe(heard.id));
    }
    seconds = now.positionSeconds?.toDouble();
    _keepTime();
    changed();
  }

  Future<void> _describe(String id) async {
    try {
      final known = await shelf.item(source.id, id);
      if (closed || track?.id != id) return;
      track = known;
      length = known.details?.seconds?.toDouble();
      changed();
    } on ApiFailure catch (_) {}
  }

  void _keepTime() {
    if (!_playing && !watched) {
      _clock?.cancel();
      _clock = null;
      return;
    }
    _clock ??= Timer.periodic(_second, (_) {
      if (_playing && seconds != null) {
        seconds = (seconds! + 1).clamp(0, length ?? double.infinity);
        changed();
      }
      if (++_since >= (watched ? watchedEvery : usuallyEvery)) {
        _since = 0;
        unawaited(look());
      }
    });
  }

  void _refused(ApiFailure failure) {
    final why = switch (failure.code) {
      'music_destination_gone' => MusicTrouble.lostPlace,
      'music_destination_needed' => MusicTrouble.needsPlace,
      'music_destination_busy' => MusicTrouble.busyPlace,
      'music_not_signed_in' => MusicTrouble.signIn,
      'music_not_found' => MusicTrouble.missing,
      'music_cannot_play' => MusicTrouble.cannotPlay,
      'music_source_not_found' => MusicTrouble.gone,
      _ => failure.signedOut ? MusicTrouble.gone : null,
    };
    waiting = why == null;
    if (why != null) {
      trouble = why;
      _playing = false;
      _keepTime();
    }
    changed();
  }

  void refuse(ApiFailure failure) => _refused(failure);

  Future<void> leave() async {
    try {
      final _ = await shelf.tell(
        source.id,
        const MusicCommand(action: MusicAction.pause),
      );
      if (_speaking && lowers) {
        final _ = await shelf.tell(source.id, _loud(1));
      }
    } on ApiFailure catch (_) {}
  }

  Future<bool> _tell(MusicCommand command) async {
    final turn = ++_turn;
    try {
      final now = await shelf.tell(source.id, command);
      if (turn == _turn && !closed) _took(now);
      return true;
    } on ApiFailure catch (failure) {
      if (turn == _turn && !closed) {
        _refused(failure);
      }
      return false;
    }
  }

  @override
  Future<void> play(MusicChoice choice) async {
    final same = _started && sameMusic(opened, choice);
    if (same && _playing && trouble == null) return;
    opened = choice;
    trouble = null;
    _playing = true;
    changed();
    final told = await _tell(
      MusicCommand(action: MusicAction.play, item: same ? null : choice.item),
    );
    if (told) {
      _started = true;
    } else if (!waiting) {
      _playing = false;
    } else {
      _playing = false;
      trouble = MusicTrouble.silent;
      changed();
    }
  }

  @override
  Future<void> pause() async {
    if (!_playing || !_started) return;
    _playing = false;
    changed();
    await _tell(const MusicCommand(action: MusicAction.pause));
  }

  @override
  Future<void> next() => _tell(const MusicCommand(action: MusicAction.next));

  @override
  Future<void> seek(double to) async {
    seconds = to;
    changed();
    await _tell(MusicCommand(action: MusicAction.seek, seconds: to.round()));
  }

  @override
  void setVolume(double level) {
    if (!lowers) return;
    _volume = level.clamp(0, 1);
    _send();
    changed();
  }

  @override
  void speak({required bool on}) {
    if (_speaking == on) return;
    _speaking = on;
    if (lowers && _started) _send();
  }

  void _send() {
    _sending?.cancel();
    _sending = Timer(const Duration(milliseconds: 180), () async {
      await _tell(_loud(_speaking ? quietest : 1));
      _sending = null;
    });
  }

  MusicCommand _loud(double part) => MusicCommand(
    action: MusicAction.volume,
    volume: (_volume! * part * 100).round(),
  );

  @override
  void close() {
    _turn++;
    _clock?.cancel();
    _sending?.cancel();
  }
}
