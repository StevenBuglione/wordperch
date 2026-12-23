import 'dart:math' as math;
import 'dart:typed_data';

const _bytesInAMillisecond = 48;

class PlayClock {
  final _loudness = <({int until, double level})>[];
  int _answer = 0, _began = 0, _ends = 0, _length = 0;

  void add(int answer, Uint8List pcm, int now) {
    final begins = math.max(_ends, now);
    if (answer != _answer) {
      _answer = answer;
      _began = begins;
      _length = 0;
    }
    final length = pcm.length ~/ _bytesInAMillisecond;
    _began += begins - _ends > 0 && _length > 0 ? begins - _ends : 0;
    _ends = begins + length;
    _length += length;
    _loudness.add((until: _ends, level: loudness(pcm)));
  }

  double heard(int now) =>
      _length == 0 ? 0 : ((now - _began) / _length).clamp(0, 1).toDouble();

  double level(int now) {
    _loudness.removeWhere((piece) => piece.until <= now);
    return _loudness.isEmpty ? 0 : _loudness.first.level;
  }

  void clear() {
    _answer = _began = _ends = _length = 0;
    _loudness.clear();
  }
}

double loudness(Uint8List pcm) {
  final samples = pcm.length ~/ 2;
  if (samples == 0) return 0;
  final view = ByteData.sublistView(pcm);
  var power = 0.0;
  for (var i = 0; i < samples; i++) {
    final sample = view.getInt16(i * 2, Endian.little) / 32768;
    power += sample * sample;
  }
  if (power == 0) return 0;
  final decibels = 10 * math.log(power / samples) / math.ln10;
  return ((decibels + 60) / 60).clamp(0, 1).toDouble();
}

String heardPart(String text, double share) {
  if (share >= 1) return text;
  final reached = (text.length * share).floor();
  if (reached <= 0) return '';
  final spaced = text.trim().contains(RegExp(r'\s'));
  if (!spaced) {
    final splits = (text.codeUnitAt(reached) & 0xfc00) == 0xdc00;
    return text.substring(0, splits ? reached - 1 : reached);
  }
  final end = text.substring(0, reached + 1).lastIndexOf(RegExp(r'\s'));
  return end <= 0 ? '' : text.substring(0, end).trimRight();
}
