import 'dart:async';

import 'live.dart';

class Linger {
  LivePhase? phase;
  Timer? _over;

  void keep(LivePhase shown, Duration length, void Function() over) {
    _over?.cancel();
    phase = shown;
    _over = Timer(length, () {
      phase = null;
      over();
    });
  }

  void drop() {
    _over?.cancel();
    phase = null;
  }
}
