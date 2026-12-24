import 'dart:math' as math;

import 'package:flutter/animation.dart';

import '../domain/menu_drop.dart';
import '../domain/menu_rise.dart';
import '../domain/menu_run.dart';

class MenuMotion {
  MenuMotion.held()
    : joined = false,
      plain = false,
      held = true,
      _closes = const DropRun(MenuRise.closes),
      _run = const DropRun(MenuRise.opens);

  MenuMotion({required this.joined, this.plain = false, MenuMotion? caught})
    : held = false,
      _run = _opens,
      _closes = joined
          ? const DropRun(MenuDrop.closes)
          : const DropRun(MenuDrop.opens, back: true) {
    final before = caught?._turned(_opens);
    if (before == null) return;
    _run = before;
    taken = true;
    _seen = caught!.presence;
    caught.left = true;
  }

  static const _opens = DropRun(MenuDrop.opens);
  final bool joined, plain, held;
  final DropRun _closes;
  DropRun _run;
  double _from = 0, _to = 1;
  Animation<double>? shown;
  DropPlace? place;
  bool taken = false, left = false;
  double _seen = 0;
  (DropRun, double, bool)? _at;
  DropPose? _drawn;

  static const _appears = 58.0, _thins = 120.0, _gone = 240.0;

  double get _ms {
    if (_from == _to) return _run.lasts;
    final at = shown?.value ?? _from;
    return ((at - _from) / (_to - _from)).clamp(0.0, 1.0) * _run.lasts;
  }

  bool get closing => _to == 0 && !left && (shown?.isAnimating ?? false);

  double? get leaves => _to == 1
      ? null
      : left
      ? _run.lasts
      : _ms;

  DropPose pose(DropPlace place) {
    final at = (_run, _ms, left);
    if (_drawn case final drawn? when at == _at && place == this.place) {
      return drawn;
    }
    _at = at;
    final now = _run.pose(at.$2, this.place = place);
    return _drawn = left ? now.emptied : now;
  }

  bool get writes => !left && _run.writes(_ms);

  double get presence => switch (place) {
    final place? when held => pose(place).glass,
    null when held => 0,
    _ => _presence,
  };

  double get _presence => _to == 1
      ? _seen + (1 - _seen) * math.min(1, _ms / _appears)
      : _seen *
            (plain && joined
                ? ((_gone - _ms) / (_gone - _thins)).clamp(0.0, 1.0)
                : math.min(1, 2 * (1 - _ms / _run.lasts)));

  DropRun _turned(DropRun next) =>
      place == null ? next : _run.turned(next, _ms, place!);

  Simulation open() => _Even(0, 1, _run.lasts);

  Simulation close() {
    final at = shown?.value ?? 1;
    _seen = presence;
    _run = at == 1 ? _closes : _turned(_closes);
    _from = at;
    _to = 0;
    return _Even(at, 0, _run.lasts);
  }
}

class _Even extends Simulation {
  _Even(this.from, this.to, this.ms);
  final double from, to, ms;

  @override
  double x(double time) =>
      from + (to - from) * (time * 1000 / ms).clamp(0.0, 1.0);

  @override
  double dx(double time) => isDone(time) ? 0 : (to - from) * 1000 / ms;

  @override
  bool isDone(double time) => time * 1000 >= ms;
}
