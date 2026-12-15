import 'dart:async';
import 'package:flutter/foundation.dart';

const rates = ['1×', '1.25×', '1.5×', '2×'];
const sleeps = ['Off', '15 minutes', '30 minutes', 'End of chapter'];
const voices = ['River · Warm', 'Ash · Clear', 'Original recording'];
const music = ['Off', 'Night crossing · Spotify', 'Harbour · Apple Music'];

/// Synthetic transport. Elapsed time uses quarter seconds to avoid truncating rates.
class Narration extends ChangeNotifier {
  int rate = 0, sleep = 0, voice = 0, track = 0;
  final _marks = <(int, int, int)>{};
  final _positions = <(int, int), int>{};
  Timer? _clock;
  int _elapsed = 0;
  int _id = 0, _part = 0, _duration = 1;
  bool get playing => _clock != null;
  int get id => _id;
  int get part => _part;
  int get seconds => (_positions[(_id, _part)] ?? 0) ~/ 4;
  int get length => _duration;
  double get progress => seconds / _duration;
  bool get marked => _marks.contains((_id, _part, seconds));
  void mark() {
    final key = (_id, _part, seconds);
    if (!_marks.remove(key)) _marks.add(key);
    notifyListeners();
  }

  void load(int id, int index, int seconds) {
    _stop();
    _id = id;
    _part = index;
    _duration = seconds;
    notifyListeners();
  }

  void seek(int time) {
    _positions[(_id, _part)] = time.clamp(0, _duration) * 4;
    if (time >= length) _stop();
    notifyListeners();
  }

  void setTimer(int choice) {
    sleep = choice;
    _elapsed = 0;
    notifyListeners();
  }

  void change(void Function() update) {
    update();
    notifyListeners();
  }

  void toggle() {
    if (playing) {
      pause();
      return;
    }
    if (seconds == length) _positions[(_id, _part)] = 0;
    _clock = Timer.periodic(const Duration(seconds: 1), (_) => tick());
    notifyListeners();
  }

  @visibleForTesting
  void tick() {
    if (!playing) return;
    final current = (_id, _part);
    _positions[current] = ((_positions[current] ?? 0) + [4, 5, 6, 8][rate])
        .clamp(0, length * 4);
    _elapsed++;
    if (seconds >= length ||
        sleep == 1 && _elapsed >= 900 ||
        sleep == 2 && _elapsed >= 1800) {
      _stop();
      if (sleep == 3 ||
          sleep == 1 && _elapsed >= 900 ||
          sleep == 2 && _elapsed >= 1800) {
        sleep = 0;
        _elapsed = 0;
      }
    }
    notifyListeners();
  }

  void _stop() {
    _clock?.cancel();
    _clock = null;
  }

  void pause() {
    if (!playing) return;
    _stop();
    notifyListeners();
  }

  @override
  void dispose() {
    _stop();
    super.dispose();
  }
}
