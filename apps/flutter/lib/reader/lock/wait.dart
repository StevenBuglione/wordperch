import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../data/app_lock.dart';
import '../i18n/language.dart';

String waitLabel(ReaderStrings w, Duration wait) {
  final seconds = (wait.inMilliseconds / 1000).ceil();
  if (seconds < 60) {
    return seconds == 1 ? w.lockWaitSecond : w.lockWaitSeconds(seconds);
  }
  final minutes = (seconds / 60).ceil();
  return minutes == 1 ? w.lockWaitMinute : w.lockWaitMinutes(minutes);
}

class PasswordWait extends ChangeNotifier {
  PasswordWait(this.keeper);
  final AppLockKeeper keeper;
  Duration left = Duration.zero, spoken = Duration.zero;
  Timer? _timer;
  bool _disposed = false;
  bool get blocked => left > Duration.zero;

  Future<void> check() async {
    final next = await keeper.remaining();
    if (_disposed) return;
    if (!blocked) spoken = next;
    if (next == left) return;
    left = next;
    if (blocked) {
      _timer ??= Timer.periodic(
        const Duration(seconds: 1),
        (_) => unawaited(check()),
      );
    } else {
      _timer?.cancel();
      _timer = null;
    }
    notifyListeners();
  }

  @override
  void dispose() {
    _disposed = true;
    _timer?.cancel();
    super.dispose();
  }
}
