import 'package:flutter/foundation.dart';

final liveVoice = LiveVoiceUse();

class LiveVoiceUse extends ValueNotifier<bool> {
  LiveVoiceUse() : super(false);
  int _talks = 0;

  VoidCallback begin() {
    _talks++;
    value = true;
    var over = false;
    return () {
      if (over) return;
      over = true;
      value = --_talks > 0;
    };
  }
}
