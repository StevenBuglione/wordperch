import 'dart:math' as math;
import 'dart:typed_data';

const _bytesInAMillisecond = 48;
const meterStep = 40;

typedef _Heard = ({int from, int until, double level});

const _Heard _nothing = (from: 0, until: 0, level: 0);

class PlayClock {
  PlayClock({this.holds = 0, this.behind});
  final int holds;
  final int? behind;
  final _loudness = <_Heard>[];
  _Heard _last = _nothing;
  int _answer = 0, _began = 0, _ends = 0, _length = 0;

  int get answer => _answer;

  void add(int answer, Uint8List pcm, int now) {
    if (behind case final most? when _ends > now + most) {
      _loudness.clear();
      _ends = now;
    }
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
    _measure(pcm, begins);
  }

  void _measure(Uint8List pcm, int begins) {
    const step = meterStep * _bytesInAMillisecond;
    for (var at = 0; at < pcm.length; at += step) {
      final end = math.min(at + step, pcm.length);
      _loudness.add((
        from: begins + at ~/ _bytesInAMillisecond,
        until: begins + end ~/ _bytesInAMillisecond,
        level: loudness(Uint8List.sublistView(pcm, at, end)),
      ));
    }
  }

  double heard(int now) => _length == 0 ? 0 : milliseconds(now) / _length;

  int milliseconds(int now) => (now - _began).clamp(0, _length);

  double level(int now) {
    while (_loudness.isNotEmpty && _loudness.first.until <= now) {
      _last = _loudness.removeAt(0);
    }
    if (_loudness.isNotEmpty && _loudness.first.from <= now) {
      return _loudness.first.level;
    }
    return now < _last.until + holds ? _last.level : 0;
  }

  bool quiet(int now) => _loudness.isEmpty || _loudness.last.until <= now;

  void stop(int now) => _loudness.removeWhere((piece) => piece.from >= now);

  void clear() {
    _answer = _began = _ends = _length = 0;
    _last = _nothing;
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
