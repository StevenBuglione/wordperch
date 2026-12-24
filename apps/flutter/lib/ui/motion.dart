import 'dart:async';

import 'package:flutter/physics.dart';
import 'package:material_ui/material_ui.dart';

import 'adaptive.dart';
import 'tokens.dart';

export 'tokens.dart' show UiSpring;

const curve = Curves.easeOutCubic;
Duration motion(BuildContext c, int ms) => MediaQuery.disableAnimationsOf(c)
    ? Duration.zero
    : Duration(milliseconds: displayOf(c).mobile ? phoneMotion(ms) : ms);

int phoneMotion(int ms) =>
    ms <= UiMotion.phone.first - 40 || ms >= UiMotion.phone.last + 80
    ? ms
    : UiMotion.phone.reduce(
        (best, step) => (step - ms).abs() < (best - ms).abs() ? step : best,
      );

const crossfade = Duration(milliseconds: 160);

class SpringCurve extends Curve {
  SpringCurve(SpringDescription feel) : _way = SpringSimulation(feel, 0, 1, 0);
  final SpringSimulation _way;

  static final grow = SpringCurve(UiSpring.grow);
  static final shrink = SpringCurve(UiSpring.shrink);
  static final lower = SpringCurve(UiSpring.lower);
  static final sheet = SpringCurve(UiSpring.sheet);

  late final Duration time = _settles();

  Duration _settles() {
    var frame = 1;
    while (frame < 240 &&
        ((_way.x(frame / 120) - 1).abs() > .001 ||
            _way.dx(frame / 120).abs() > .03)) {
      frame++;
    }
    return Duration(microseconds: frame * 1000000 ~/ 120);
  }

  @override
  double transformInternal(double t) =>
      _way.x(t * time.inMicroseconds / Duration.microsecondsPerSecond);
}

class MenuGrowth extends CurvedAnimation {
  MenuGrowth(Animation<double> menu)
    : super(
        parent: menu,
        curve: SpringCurve.grow,
        reverseCurve: SpringCurve.shrink.flipped,
      );

  bool get closing => parent.status == AnimationStatus.reverse;
  bool get home => closing && value <= .02;
  double get button => closing
      ? (1 - value / .1).clamp(0, 1)
      : (1 - parent.value / .25).clamp(0, 1);
}

extension SpringTo on AnimationController {
  bool get peaked => !isAnimating || value > .5 && velocity <= 0;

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
