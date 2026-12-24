import 'dart:math' as math;
import 'dart:typed_data';

class Loudness {
  Loudness(Uint8List pcm, {int rate = 24000}) : _levels = _measure(pcm, rate);
  static const _slice = Duration(milliseconds: 30);
  final List<double> _levels;

  double at(Duration time) {
    final slice = time.inMicroseconds ~/ _slice.inMicroseconds;
    return slice < 0 || slice >= _levels.length ? 0 : _levels[slice];
  }

  static List<double> _measure(Uint8List pcm, int rate) {
    final sound = ByteData.sublistView(pcm);
    final wide = rate * _slice.inMilliseconds ~/ 1000;
    final count = pcm.length ~/ 2;
    return [
      for (var from = 0; from < count; from += wide)
        _level(sound, from, math.min(from + wide, count)),
    ];
  }

  static double _level(ByteData sound, int from, int to) {
    var power = 0.0;
    for (var i = from; i < to; i++) {
      final value = sound.getInt16(i * 2, Endian.little) / 32768;
      power += value * value;
    }
    final decibels =
        10 * math.log(math.max(power / (to - from), 1e-9)) / math.ln10;
    return ((decibels + 46) / 34).clamp(0.0, 1.0);
  }
}
