import 'dart:math' as math;
import 'dart:typed_data';

const _rate = 24000;
const _loudest = .3;

typedef _Note = ({double pitch, double at, double lasts});

final Uint8List readyTone = _tone(const [
  (pitch: 523.25, at: 0, lasts: .30),
  (pitch: 783.99, at: .11, lasts: .42),
]);

final Uint8List hangUpTone = _tone(const [
  (pitch: 587.33, at: 0, lasts: .26),
  (pitch: 392.00, at: .13, lasts: .40),
]);

int toneLength(Uint8List pcm) => pcm.length * 1000 ~/ (_rate * 2);

double _voice(_Note note, double at) {
  final since = at - note.at;
  if (since < 0 || since >= note.lasts) return 0;
  final swell = math.min(1.0, since / .012);
  final left = math.min(1.0, (note.lasts - since) / .06);
  final fades = math.exp(-since * 9);
  final turn = 2 * math.pi * note.pitch * since;
  final bell =
      math.sin(turn) +
      .22 * math.sin(turn * 2) * math.exp(-since * 10) +
      .08 * math.sin(turn * 3) * math.exp(-since * 18);
  return swell * left * fades * bell;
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
