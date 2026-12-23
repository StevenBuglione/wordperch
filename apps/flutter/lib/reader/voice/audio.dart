import 'package:flutter/foundation.dart';

abstract interface class VoiceAudio {
  int get delay;
  Future<bool> hear(ValueChanged<Uint8List> chunk, {VoidCallback? lost});
  void stopHearing();
  void play(Uint8List pcm, VoidCallback drained);
  void silence();
  void release();
}
