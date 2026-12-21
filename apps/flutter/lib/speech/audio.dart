import 'dart:typed_data';

typedef AudioProgress = void Function(double fraction);

abstract interface class AudioOutput {
  void prepare();
  Future<bool> play(Uint8List audio, String type, AudioProgress onProgress);
  void stop();
  void dispose();
}
