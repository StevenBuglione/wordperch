import 'dart:async';

import '../../speech/music_output.dart';

class SampleOutput implements MusicOutput {
  Timer? _clock;
  double _seconds = 0, _times = 1;
  int _load = 0;
  bool _ready = false;
  @override
  void Function(MusicSignal signal)? onSignal;
  @override
  void Function(double seconds, double? length)? onPlace;
  @override
  void Function(double seconds)? onSeek;
  @override
  bool get adjusts => true;

  @override
  Future<bool> othersPlaying() async => false;

  @override
  Future<bool> load(MusicSound sound) async {
    clear();
    final load = _load;
    await sound.open();
    return _ready = load == _load;
  }

  @override
  void play() {
    if (!_ready) return;
    _clock ??= Timer.periodic(const Duration(seconds: 1), (_) {
      onPlace?.call(_seconds += _times, null);
    });
    onSignal?.call(MusicSignal.sounding);
  }

  @override
  void pause() {
    _clock?.cancel();
    _clock = null;
  }

  @override
  void seek(double seconds) => _seconds = seconds;
  @override
  void volume(double level) {}
  @override
  void rate(double times) => _times = times;

  @override
  void clear() {
    pause();
    _load++;
    _ready = false;
    _seconds = 0;
  }

  @override
  void show(MusicShown? shown) {}

  @override
  void dispose() {
    clear();
    onSignal = null;
    onPlace = null;
    onSeek = null;
  }
}
