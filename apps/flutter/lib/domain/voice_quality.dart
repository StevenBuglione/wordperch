abstract interface class SoundRoutes {
  int get moves;
}

class VoiceQuality {
  VoiceQuality(this._opened);
  final int _opened;
  int? connected, firstSound, _asked, _ranOut;
  int dropouts = 0;

  void connects(int now) => connected ??= now - _opened;
  void asks(int now) => _asked = now;

  void sounds(int answer, int now) {
    if (_asked case final asked? when firstSound == null) {
      firstSound = now - asked;
    }
    if (_ranOut == answer) dropouts++;
    _ranOut = null;
  }

  void runsOut(int answer) => _ranOut = answer;
  void rests() => _ranOut = null;
}
