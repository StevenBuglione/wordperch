import 'package:flutter/foundation.dart';
import 'package:flutter/painting.dart';

import 'tokens.dart';

abstract final class FootRoom {
  static const _tallestStrip = 40.0;

  static bool hasButtons(double safe) => safe > _tallestStrip;

  static double over(double safe, {required double otherwise}) =>
      hasButtons(safe) ? safe + UiSize.barGap : otherwise;

  static double right(EdgeInsets safe) =>
      !kIsWeb && defaultTargetPlatform == TargetPlatform.android
      ? safe.right
      : 0;
}
