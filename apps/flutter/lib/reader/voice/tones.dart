import 'dart:math' as math;
import 'dart:typed_data';

const _rate = 24000;
const _loudest = .22;
const _low = 440.0, _high = 659.26;

typedef _Note = ({double pitch, double at, double lasts});

final Uint8List readyTone = _tone(const [
  (pitch: _low, at: 0, lasts: .30),
  (pitch: _high, at: .11, lasts: .36),
]);

final Uint8List hangUpTone = _tone(const [
  (pitch: _high, at: 0, lasts: .28),
  (pitch: _low, at: .12, lasts: .38),
]);

int toneLength(Uint8List pcm) => pcm.length * 1000 ~/ (_rate * 2);

double _eased(double part) => .5 - .5 * math.cos(math.pi * part.clamp(0, 1));

double _voice(_Note note, double at) {
  final since = at - note.at;
  if (since < 0 || since >= note.lasts) return 0;
  final swell = _eased(since / .028);
  final left = _eased((note.lasts - since) / .14);
  final fades = math.exp(-since * 6.5);
  double wave(double times) =>
      math.sin(2 * math.pi * note.pitch * times * since);
  final warm =
      .5 * wave(.9985) +
      .5 * wave(1.0015) +
      .16 * wave(2) * math.exp(-since * 9) +
      .05 * wave(3) * math.exp(-since * 20);
  return swell * left * fades * warm;
}

Uint8List _tone(List<_Note> notes) {
  final ends = notes.map((note) => note.at + note.lasts).reduce(math.max);
  final heard = [
    for (var i = 0; i < (ends * _rate).ceil(); i++)
      notes.fold<double>(0, (sum, note) => sum + _voice(note, i / _rate)),
  ];
  final peak = heard.fold<double>(0, (most, now) => math.max(most, now.abs()));
  final bytes = ByteData(heard.length * 2);
  for (final (i, now) in heard.indexed) {
    bytes.setInt16(
      i * 2,
      (now / peak * _loudest * 32767).round(),
      Endian.little,
    );
  }
  return bytes.buffer.asUint8List();
}
