import 'package:flutter/foundation.dart';

/// A short-lived device input/output pair. Nothing is recorded on disk.
abstract interface class VoiceAudio {
  Future<bool> hear(ValueChanged<Uint8List> chunk);
  void stopHearing();
  void play(Uint8List pcm, VoidCallback drained);
  void silence();
  void release();
}
