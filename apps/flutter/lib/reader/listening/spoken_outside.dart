import 'dart:async';
import 'dart:typed_data';

import '../../speech/music_output.dart';
import '../listen_controller.dart';
import '../now_playing.dart';
import 'recorded_outside.dart';

class SpokenOutside {
  SpokenOutside(this.voice, this.controls, this.words, this.cover) {
    controls
      ..onSignal = _signal
      ..onSeek = _seek;
    voice.addListener(_soon);
    unawaited(_find());
    _soon();
  }

  static const _saveEvery = Duration(seconds: 30);

  final ListenController voice;
  final OutsideControls controls;
  final OutsideWords words;
  final Future<Uint8List?> Function(int size) cover;
  final _saved = Stopwatch()..start();
  Uint8List? _cover;
  Object? _last;
  bool _asked = false, _started = false, _closed = false;
  bool _interrupted = false;

  Future<void> _find() async {
    _cover = await cover(RecordedOutside.coverSize);
    _soon();
  }

  void _soon() {
    if (_asked || _closed) return;
    _asked = true;
    scheduleMicrotask(() {
      _asked = false;
      _update();
    });
  }

  void _update() {
    final reads = voice.readsOn;
    _started |= reads;
    if (_closed || !_started) return;
    if (reads && _saved.elapsed > _saveEvery) unawaited(_save());
    final next = (voice.moment, reads, voice.rate, _cover);
    if (next == _last) return;
    _last = next;
    controls.show(shownOutside(voice, words, playing: reads, cover: _cover));
    voice.r.showsItself = NowPlaying.shown.value = true;
  }

  Future<void> _save() async {
    _saved.reset();
    try {
      await voice.save();
    } on Object catch (_) {}
  }

  void _signal(MusicSignal signal) {
    if (_closed) return;
    switch (signal) {
      case MusicSignal.play:
        _play();
      case MusicSignal.pause || MusicSignal.lost:
        _pause();
      case MusicSignal.toggle:
        voice.readsOn ? _pause() : _play();
      case MusicSignal.interrupted:
        if (!voice.readsOn) return;
        voice.pause();
        _interrupted = true;
      case MusicSignal.resumed:
        if (_interrupted) _resume();
      case MusicSignal.unplugged:
        _rest();
      case MusicSignal.back:
        voice.jump(-voice.backBy.toDouble());
      case MusicSignal.ahead:
        voice.jump(voice.aheadBy.toDouble());
      case MusicSignal.ended ||
          MusicSignal.failed ||
          MusicSignal.waiting ||
          MusicSignal.sounding ||
          MusicSignal.next:
        return;
    }
  }

  void _play() {
    voice.music?.carryOn();
    _resume();
  }

  void _resume() {
    _interrupted = false;
    if (!voice.readsOn) voice.toggle();
  }

  void _pause() {
    voice.music?.rest();
    _rest();
  }

  void _rest() {
    _interrupted = false;
    voice.pause();
    unawaited(_save());
  }

  void _seek(double seconds) {
    final whole = voice.timeAt().whole.inMilliseconds;
    if (whole == 0) return;
    voice.seek((seconds * 1000 * voice.rate / whole).clamp(0, 1));
  }

  void dispose() {
    if (_closed) return;
    _closed = true;
    voice.removeListener(_soon);
    controls.dispose();
    if (_started) voice.r.showsItself = NowPlaying.shown.value = false;
  }
}
