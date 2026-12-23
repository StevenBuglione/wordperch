import 'dart:async';

import 'package:flutter/physics.dart';
import 'package:material_ui/material_ui.dart';

const curve = Curves.easeOutCubic;
Duration motion(BuildContext c, int ms) => MediaQuery.disableAnimationsOf(c)
    ? Duration.zero
    : Duration(milliseconds: ms);

abstract final class UiSpring {
  static final fold = _spring(520, .12);
  static final turn = _spring(420, 0);
  static final slide = _spring(340, .18);
  static final press = _spring(240, 0);
  static final follow = _spring(120, 0);
  static final grow = _spring(380, .14);

  static SpringDescription _spring(int milliseconds, double bounce) =>
      SpringDescription.withDurationAndBounce(
        duration: Duration(milliseconds: milliseconds),
        bounce: bounce,
      );
}

extension SpringTo on AnimationController {
  void spring(
    double to,
    SpringDescription feel, {
    required bool still,
    double? speed,
  }) {
    if (still) {
      value = to;
      return;
    }
    unawaited(
      animateWith(
        SpringSimulation(feel, value, to, speed ?? velocity, snapToEnd: true),
      ),
    );
  }
}
