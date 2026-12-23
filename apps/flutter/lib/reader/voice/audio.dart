import 'package:flutter/foundation.dart';

typedef Lost = void Function(String? fault);

sealed class Microphone {
  const Microphone();
}

final class MicrophoneOpen extends Microphone {
  const MicrophoneOpen();
}

final class MicrophoneRefused extends Microphone {
  const MicrophoneRefused();
}

final class MicrophoneFailed extends Microphone {
  const MicrophoneFailed(this.fault);
  final String fault;
}

Microphone microphoneFrom(Object? answer) => switch (answer) {
  true => const MicrophoneOpen(),
  'refused' => const MicrophoneRefused(),
  final String fault => MicrophoneFailed(fault),
  _ => const MicrophoneFailed('closed'),
};

abstract interface class VoiceAudio {
  int get delay;
  Future<Microphone> hear(ValueChanged<Uint8List> chunk, {Lost? lost});
  void stopHearing();
  void play(Uint8List pcm, VoidCallback drained);
  void chime(Uint8List pcm, {VoidCallback? over});
  void silence();
  Future<void> release([Uint8List? last]);
}

const longestGoodbye = Duration(milliseconds: 1200);
