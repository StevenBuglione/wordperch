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
  }) : super(settings: const RouteSettings(name: 'film'));
  final WidgetBuilder page;
  final FilmSeats seats;
  final bool rises, reduced;
  final bool Function() landing;
  bool lands = false;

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

  bool get flies =>
      !reduced &&
      switch (animation?.status) {
        AnimationStatus.reverse || AnimationStatus.dismissed => lands,
        _ => rises,
      };

  @override
  Simulation? createSimulation({required bool forward}) {
    if (reduced || !(forward ? rises : lands)) return null;
    return SpringSimulation(
      UiSpring.sheet,
      controller!.value,
      forward ? 1 : 0,
      0,
      snapToEnd: true,
    );
  }

  @override
  TickerFuture didPush() {
    if (rises && !reduced) seats.fly(aloft: true);
    return super.didPush();
  }

  @override
  bool didPop(T? result) {
    lands = landing();
    seats.fly(aloft: lands && !reduced);
    return super.didPop(result);
  }

  @override
  void dispose() {
    final seats = this.seats;
    void land() => seats.fly(aloft: false);
    if (SchedulerBinding.instance.schedulerPhase ==
        SchedulerPhase.persistentCallbacks) {
      SchedulerBinding.instance.addPostFrameCallback((_) => land());
    } else {
      land();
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
