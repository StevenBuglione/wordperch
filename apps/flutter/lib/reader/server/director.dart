import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:flutter/scheduler.dart';

import '../perch/opening.dart';
import '../perch/openings/coming_home.dart';
import '../perch/pace.dart';
import 'bird.dart';
import 'moment.dart';

class HomeDirector extends ChangeNotifier {
  HomeDirector({
    required TickerProvider clock,
    this.state = HomeState.checking,
  }) {
    _ticker = clock.createTicker(_advance);
  }

  static const settled = 9.0, lands = 2.62, away = 1.25, blinks = 9;
  static const _home = ComingHome();
  static const _never = -99.0;

  late final Ticker _ticker;
  HomeState state;
  bool still = false, arrives = false;
  double _seconds = 0,
      _worked = 0,
      _letterAt = _never,
      _turnAt = _never,
      _blinkAt = _never;
  Duration _last = Duration.zero;
  Timer? _rest;

  double get seconds => _seconds;
  double get letterTime => _seconds - _letterAt;
  bool get fetching => letterTime >= 0 && letterTime < away + lands;

  double get drift {
    if (_seconds < 4) return _seconds;
    return 4 + 1.6 * (1 - math.exp(-(_seconds - 4) / 1.6));
  }

  double get rising => drift + _worked;

  bool get _busy =>
      !still &&
      (_seconds < settled ||
          state == HomeState.busy ||
          fetching ||
          _seconds - _turnAt < 1 ||
          _seconds - _blinkAt < .2);

  void open({required bool still, required bool arrives}) {
    this.still = still;
    this.arrives = arrives && !still;
    _seconds = still ? 60 : 0;
    _wake();
  }

  void become(HomeState next) {
    if (next == state) return;
    final before = state;
    state = next;
    if (!still && next == HomeState.update && before != HomeState.checking) {
      _letterAt = _seconds;
    }
    if (!still && next.looksAtYou && !before.looksAtYou) _turnAt = _seconds;
    notifyListeners();
    _wake();
  }

  void _wake() {
    _rest?.cancel();
    if (still || _ticker.isActive) return;
    _last = Duration.zero;
    unawaited(_ticker.start());
  }

  void _advance(Duration now) {
    final step = math.min(.05, (now - _last).inMicroseconds / 1e6);
    _seconds += step;
    if (state == HomeState.busy) _worked += step;
    _last = now;
    notifyListeners();
    if (_busy) return;
    _ticker.stop();
    _rest = Timer(const Duration(seconds: blinks), () {
      _blinkAt = _seconds;
      _wake();
    });
  }

  double get _held => state == HomeState.update ? 1 : 0;

  double get landing => fetching
      ? letterTime - away - 2.1
      : arrives
      ? _seconds - 2.1
      : 9;

  BirdLook look({required bool asleep}) {
    if (fetching) return _fetch(letterTime);
    if (arrives && _seconds < lands) {
      return BirdLook(
        pose: _home.pose(_seconds) ?? const Pose(),
        letter: _held,
      );
    }
    final blink = _seconds - _blinkAt;
    return BirdLook(
      facing: state.looksAtYou
          ? still
                ? 1
                : smooth(seg(_seconds - _turnAt, 0, .4))
          : 0,
      asleep: asleep
          ? smooth(seg(_seconds, arrives ? lands : 0, lands + 1))
          : 0,
      blink: blink < .16 ? math.sin(blink / .16 * math.pi) : 0,
      breath: still || _seconds > settled
          ? 0
          : .006 * math.sin(_seconds * 2.1) * (1 - seg(_seconds, 7, settled)),
      letter: _held,
    );
  }

  BirdLook _fetch(double t) {
    if (t < away) {
      final crouch = math.sin(seg(t, 0, .22) * math.pi);
      final off = seg(t, .16, 1.05), rise = off * off;
      return BirdLook(
        pose: Pose(
          shown: 1 - seg(t, .95, 1.05),
          x: 760 * rise,
          y: -170 * out(off) - 620 * rise,
          turn: -.22 * smooth(off),
          tall: (1 - .07 * crouch) * mix(1, .72, off),
          wide: mix(1, .72, off),
          wings: smooth(seg(t, .12, .3)),
          beat: math.cos(t * 30),
        ),
      );
    }
    final pose = _home.pose(t - away);
    return BirdLook(
      pose: pose ?? const Pose(),
      letter: 1,
      letterSwing:
          .22 * math.sin(t * 9) * (1 - seg(t, away + 2.1, away + lands)),
    );
  }

  @override
  void dispose() {
    _rest?.cancel();
    _ticker.dispose();
    super.dispose();
  }
}
