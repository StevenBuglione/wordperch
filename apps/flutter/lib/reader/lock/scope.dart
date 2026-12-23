import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';

import '../../data/app_lock.dart';
import '../../data/biometrics.dart';
import '../i18n/language.dart';

class AppLockScope extends InheritedWidget {
  const AppLockScope(this.keeper, {required super.child, super.key});
  final AppLockKeeper keeper;

  static AppLockKeeper? of(BuildContext context) =>
      context.getInheritedWidgetOfExactType<AppLockScope>()?.keeper;

  @override
  bool updateShouldNotify(AppLockScope oldWidget) => keeper != oldWidget.keeper;
}

String biometricLabel(ReaderStrings w, BiometricKind kind) {
  final apple = defaultTargetPlatform == TargetPlatform.iOS;
  return switch (kind) {
    BiometricKind.face => apple ? w.lockWithFaceId : w.lockWithFace,
    _ => apple ? w.lockWithTouchId : w.lockWithFingerprint,
  };
}
