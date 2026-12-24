import 'dart:math' as math;
import 'dart:typed_data';

final Uint8List sampleSpeech = _speech(seconds: 4.2);

Uint8List _speech({required double seconds}) {
  const rate = 24000;
  final sound = Int16List((seconds * rate).toInt());
  for (var i = 0; i < sound.length; i++) {
    final at = i / rate;
    final syllable = math.sin(at * 13).abs();
    final phrase = math.sin(at * 1.9 + .3).abs();
    sound[i] = (5200 * syllable * phrase * math.sin(2 * math.pi * 170 * at))
        .round();
  }
  return sound.buffer.asUint8List();
}
