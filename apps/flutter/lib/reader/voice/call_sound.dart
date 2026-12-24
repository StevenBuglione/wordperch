import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../domain/voice_quality.dart';
import 'audio.dart';

class CallSound {
  CallSound(this._phone) {
    _calls.add(this);
    _tell();
  }
  final VoiceAudio _phone;
  static final _calls = <CallSound>{};
  static final _busy = ValueNotifier(false);
  static ValueListenable<bool> get busy => _busy;
  _Part? _line, _sounding;
  Future<void>? _closing;
  bool _closed = false, _held = false;

  bool get held => _held;
  set held(bool value) {
    if (_held == value) return;
    _held = value;
    if (!value) return;
    final cut = _sounding;
    _sounding = null;
    _phone
      ..stopHearing()
      ..silence();
    cut?._cut();
  }

  static void _tell() => _busy.value = _calls.isNotEmpty;

  VoiceAudio line() {
    _line?._leave();
    return _line = _Part(this, speaks: true);
  }

  VoiceAudio samples() => _Part(this, speaks: false);

  Future<void> close([Uint8List? last]) => _closing ??= _close(last);

  Future<void> _close(Uint8List? last) async {
    _closed = true;
    _line = null;
    final cut = _sounding;
    _sounding = null;
    if (cut != null && !cut.speaks) _phone.silence();
    cut?._cut();
    await _phone.release(last);
    _calls.remove(this);
    _tell();
  }
}

class _Part implements VoiceAudio, SoundRoutes {
  _Part(this._call, {required this.speaks});
  final CallSound _call;
  final bool speaks;
  VoidCallback? _drained;
  bool _left = false;

  bool get _open => !_left && !_call._closed;
  bool get _sounds => _call._sounding == this;

  void _cut() {
    final drained = _drained;
    _drained = null;
    drained?.call();
  }

  @override
  int get delay => _call._phone.delay;

  @override
  int get moves => switch (_call._phone) {
    final SoundRoutes routes => routes.moves,
    _ => 0,
  };

  @override
  Future<Microphone> hear(ValueChanged<Uint8List> chunk, {Lost? lost}) async =>
      _open && speaks && !_call._held
      ? _call._phone.hear(chunk, lost: lost)
      : const MicrophoneFailed('closed');

  @override
  void stopHearing() {
    if (_open && speaks) _call._phone.stopHearing();
  }

  @override
  void play(Uint8List pcm, VoidCallback drained) {
    final other = _call._sounding;
    if (!_open || _call._held || !speaks && (other?.speaks ?? false)) {
      return drained();
    }
    if (other != this) {
      if (other != null) _call._phone.silence();
      _call._sounding = this;
      other?._cut();
    }
    _drained = drained;
    _call._phone.play(pcm, () {
      if (_drained != drained) return;
      if (_sounds) _call._sounding = null;
      _cut();
    });
  }

  @override
  void chime(Uint8List pcm, {VoidCallback? over}) =>
      _open && !_call._held && _call._sounding == null
      ? _call._phone.chime(pcm, over: over)
      : over?.call();

  @override
  void silence() {
    _drained = null;
    if (!_open || !_sounds) return;
    _call._sounding = null;
    _call._phone.silence();
  }

  void _leave() {
    if (_left) return;
    stopHearing();
    silence();
    _left = true;
  }

  @override
  Future<void> release([Uint8List? last]) async {
    if (last != null && _open) return _call.close(last);
    _leave();
  }
}
