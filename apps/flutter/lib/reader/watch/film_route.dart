import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/physics.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';

import '../../ui/faded_glass.dart';
import '../../ui/motion.dart';
import 'film_seat.dart';

class FilmRoute<T> extends PageRoute<T> {
  FilmRoute({
    required this.page,
    required this.seats,
    required this.rises,
    required this.reduced,
    required this.landing,
    required this.lifted,
    required this.arrived,
    required this.gone,
    this.runs = false,
  }) : super(settings: const RouteSettings(name: 'film'));
  final WidgetBuilder page;
  final FilmSeats seats;
  final bool rises, reduced, runs;
  final bool Function() landing;
  final VoidCallback lifted, arrived, gone;
  bool lands = false;
  bool _pulled = false, _dropped = false, _landed = false;
  double _speed = 0, _travel = _least, _pull = 0;
  Rect? _seat;

  static const covered = .7;
  static const _least = 160.0, _enough = 96.0;
  static const _fast = 620.0, _back = -160.0;

  static FilmRoute<Object?>? of(BuildContext context) =>
      switch (ModalRoute.of(context)) {
        final FilmRoute<Object?> route => route,
        _ => null,
      };

  @override
  Color? get barrierColor => null;
  @override
  String? get barrierLabel => null;
  @override
  bool get maintainState => true;
  @override
  Duration get transitionDuration =>
      reduced ? crossfade : const Duration(milliseconds: 280);
  @override
  Duration get reverseTransitionDuration =>
      reduced ? crossfade : const Duration(milliseconds: 220);

  bool get _leaves => switch (animation?.status) {
    AnimationStatus.reverse || AnimationStatus.dismissed => true,
    _ => false,
  };

  bool get flies => !reduced && (_pulled || (_leaves ? lands : rises));
  bool get stills => !_pulled && (_leaves ? !_dropped : !runs);
  bool get pulled => _pulled;

  bool get _covers =>
      flies &&
      !_pulled &&
      animation?.status == AnimationStatus.forward &&
      animation!.value >= covered;

  Rect? get seat => _covers ? _seat : _seat = seats.place;

  @override
  Simulation? createSimulation({required bool forward}) {
    if (reduced || !(forward ? rises : lands)) return null;
    return SpringSimulation(
      UiSpring.sheet,
      controller!.value,
      forward ? 1 : 0,
      forward ? 0 : _speed,
      snapToEnd: true,
    );
  }

  @override
  void install() {
    super.install();
    controller!
      ..addStatusListener(_moved)
      ..addListener(_cover);
  }

  void _cover() {
    if (_covers && overlayEntries.isNotEmpty) {
      overlayEntries.first.opaque = true;
    }
  }

  void _moved(AnimationStatus status) {
    if (status == AnimationStatus.completed) arrived();
    if (status == AnimationStatus.dismissed) _land();
  }

  void _land() {
    if (_landed) return;
    _landed = true;
    seats.fly(aloft: false);
    gone();
  }

  void pull(double travel) {
    final way = controller;
    if (way == null || !isCurrent || way.isAnimating && !_pulled) return;
    way.stop();
    _travel = math.max(_least, travel);
    _pull = (1 - way.value) * _travel;
    _pulled = true;
    if (reduced) return;
    arrived();
    seats.fly(aloft: true);
  }

  void drag(double by) {
    if (!_pulled || !isCurrent) return;
    _pull = math.max(0, _pull + by);
    if (!reduced) controller?.value = (1 - _pull / _travel).clamp(.02, 1);
  }

  bool release(double speed) {
    final way = controller;
    if (!_pulled || way == null) return false;
    _speed = -speed / _travel;
    if (isCurrent && (speed > _fast || speed > _back && _pull > _enough)) {
      return true;
    }
    if (reduced) {
      _rest();
      return false;
    }
    unawaited(
      way
          .animateWith(
            SpringSimulation(
              UiSpring.sheet,
              way.value,
              1,
              _speed,
              snapToEnd: true,
            ),
          )
          .then<void>((_) => _rest()),
    );
    return false;
  }

  void _rest() {
    if (!isCurrent) return;
    _pulled = false;
    seats.fly(aloft: false);
  }

  void drop() {
    _dropped = true;
    navigator?.pop();
  }

  @override
  TickerFuture didPush() {
    SchedulerBinding.instance.addPostFrameCallback((_) {
      if (!isActive) return;
      if (rises && !reduced) seats.fly(aloft: true);
      lifted();
    });
    return super.didPush();
  }

  @override
  bool didPop(T? result) {
    lands = _dropped || landing();
    seats.fly(aloft: lands && !reduced);
    return super.didPop(result);
  }

  @override
  void dispose() {
    if (SchedulerBinding.instance.schedulerPhase ==
        SchedulerPhase.persistentCallbacks) {
      SchedulerBinding.instance.addPostFrameCallback((_) => _land());
    } else {
      _land();
    }
    super.dispose();
  }

  @override
  Widget buildPage(
    BuildContext context,
    Animation<double> animation,
    Animation<double> secondaryAnimation,
  ) => page(context);

  @override
  Widget buildTransitions(
    BuildContext context,
    Animation<double> animation,
    Animation<double> secondaryAnimation,
    Widget child,
  ) => AnimatedBuilder(
    animation: animation,
    child: child,
    builder: (_, child) =>
        FadedGlass(flies ? 1 : animation.value, child: child!),
  );
}
