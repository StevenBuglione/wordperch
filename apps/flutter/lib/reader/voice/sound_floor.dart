abstract interface class Speaks {
  bool get sounding;
  bool get canCarryOn;
  void giveWay();
  void carryOn();
}

class SoundFloor {
  static final shared = SoundFloor();
  Speaks? _holder;

  Speaks? take(Speaks speaker) {
    final last = _holder;
    if (last == speaker) return null;
    _holder = speaker;
    if (last == null) return null;
    final cut = last.sounding;
    last.giveWay();
    return cut ? last : null;
  }

  void leave(Speaks speaker) {
    if (_holder == speaker) _holder = null;
  }
}
