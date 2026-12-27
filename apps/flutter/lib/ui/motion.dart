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

Duration unlessStill(BuildContext c, Duration time) =>
    MediaQuery.disableAnimationsOf(c) ? Duration.zero : time;

extension Glide on ScrollPosition {
  Future<void> glide(double to, Duration time, {Curve along = curve}) async =>
      time == Duration.zero
      ? jumpTo(to)
      : await animateTo(to, duration: time, curve: along);
}

extension GlidePlace on ScrollController {
  Future<void> glide(double to, Duration time, {Curve along = curve}) =>
      Future.wait([
        for (final position in positions.toList())
          position.glide(to, time, along: along),
      ]);
}

extension GlidePages on PageController {
  Future<void> glideToPage(
    int to,
    Duration time, {
    Curve along = curve,
  }) async => time == Duration.zero
      ? jumpToPage(to)
      : await animateToPage(to, duration: time, curve: along);
}

class SpringCurve extends Curve {
  SpringCurve(SpringDescription feel) : _way = SpringSimulation(feel, 0, 1, 0);
  final SpringSimulation _way;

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
