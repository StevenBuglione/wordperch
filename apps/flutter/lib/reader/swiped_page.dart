import 'dart:math' as math;

import 'package:cupertino_ui/cupertino_ui.dart'
    show
        CupertinoFullscreenDialogTransition,
        CupertinoPageRoute,
        CupertinoPageTransition;
import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart' show PredictiveBackEvent;
import 'package:material_ui/material_ui.dart';

import '../ui/adaptive.dart';
import '../ui/hand_speed.dart';
import '../ui/swipe_rule.dart';
import 'navigation.dart';

mixin SwipedPage<T> on PageRoute<T> implements LeavesQuietly {
  static const settles = Duration(milliseconds: 350);
  static const curve = Curves.fastEaseInToSlowEaseOut;

  bool get still => false;

  @override
  Duration get transitionDuration =>
      still ? Duration.zero : super.transitionDuration;

  @override
  Duration get reverseTransitionDuration =>
      still ? Duration.zero : super.reverseTransitionDuration;

  bool _leaving = false;

  @override
  bool didPop(T? result) {
    _leaving = controller?.isCompleted ?? false;
    return super.didPop(result);
  }

  @override
  Curve get barrierCurve => _WithThePage(this);

  @override
  void leaveQuietly({required bool quiet}) => controller?.reverseDuration =
      quiet ? Duration.zero : reverseTransitionDuration;

  @override
  void handleCommitBackGesture() => letGo(leaves: true);

  @override
  void handleCancelBackGesture() => letGo(leaves: false);

  void letGo({required bool leaves}) {
    final pages = navigator;
    final AnimationController? travel = controller;
    if (pages == null || travel == null) return;
    final time = still ? Duration.zero : settles;
    if (isCurrent ? leaves : !isActive) {
      if (isCurrent) pages.pop();
      if (travel.isAnimating) {
        travel.animateBack(0, duration: time, curve: curve);
      }
    } else {
      travel.animateTo(1, duration: time, curve: curve);
    }
    if (!travel.isAnimating) return pages.didStopUserGesture();
    void rested(AnimationStatus _) {
      travel.removeStatusListener(rested);
      pages.didStopUserGesture();
    }

    travel.addStatusListener(rested);
  }

  @override
  Widget buildTransitions(
    BuildContext context,
    Animation<double> animation,
    Animation<double> secondaryAnimation,
    Widget child,
  ) {
    final held = SwipeBack(this, edge: !fullscreenDialog, child: child);
    if (still) return held;
    final linear = popGestureInProgress;
    return fullscreenDialog
        ? CupertinoFullscreenDialogTransition(
            primaryRouteAnimation: animation,
            secondaryRouteAnimation: secondaryAnimation,
            linearTransition: linear,
            child: held,
          )
        : CupertinoPageTransition(
            primaryRouteAnimation: animation,
            secondaryRouteAnimation: secondaryAnimation,
            linearTransition: linear,
            child: held,
          );
  }
}

class _WithThePage extends Curve {
  const _WithThePage(this.page);
  final SwipedPage<dynamic> page;

  @override
  double transformInternal(double t) => page.popGestureInProgress
      ? t
      : page._leaving
      ? 1 - SwipedPage.curve.transform(1 - t)
      : SwipedPage.curve.transform(t);
}

class SwipedRoute<T> extends CupertinoPageRoute<T> with SwipedPage<T> {
  SwipedRoute({
    required super.builder,
    required this.still,
    super.settings,
    super.fullscreenDialog,
    super.allowSnapshotting,
  });

  @override
  final bool still;

  static bool fits(BuildContext context) =>
      !displayOf(context).couch &&
      const {
        TargetPlatform.android,
        TargetPlatform.iOS,
      }.contains(Theme.of(context).platform);
}

class SwipeBack extends StatefulWidget {
  const SwipeBack(
    this.page, {
    required this.child,
    this.edge = true,
    super.key,
  });
  final SwipedPage<dynamic> page;
  final bool edge;
  final Widget child;

  @override
  State<SwipeBack> createState() => _SwipeBackState();
}

class _SwipeBackState extends State<SwipeBack> with WidgetsBindingObserver {
  late final HorizontalDragGestureRecognizer _drag;
  NavigatorState? _swiping;
  double _left = 1;

  SwipedPage<dynamic> get page => widget.page;

  bool get _free =>
      mounted &&
      _swiping == null &&
      page.isCurrent &&
      page.popGestureEnabled &&
      TickerMode.valuesOf(context).enabled &&
      ReaderNavigation.of(context)?.covering != true;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    _drag = HorizontalDragGestureRecognizer(debugOwner: this)
      ..velocityTrackerBuilder = handSpeed
      ..onStart = ((_) => _start())
      ..onUpdate = ((move) => _follow(_left - _forward(move.primaryDelta!)))
      ..onEnd = ((end) => _end(_forward(end.primaryVelocity ?? 0)))
      ..onCancel = (() => _end(0));
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _drag.dispose();
    if (_swiping case final pages?) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (pages.mounted) pages.didStopUserGesture();
      });
    }
    super.dispose();
  }

  double _forward(double pixels) {
    final across = pixels / math.max(1, context.size!.width);
    return Directionality.of(context) == TextDirection.rtl ? -across : across;
  }

  void _start() {
    if (!_free) return;
    _swiping = page.navigator;
    _left = 1;
    page.handleStartBackGesture(progress: 1);
  }

  void _follow(double left) {
    if (_swiping == null) return;
    _left = left.clamp(0.0, 1.0);
    page.handleUpdateBackGestureProgress(progress: _left);
  }

  void _end(double speed) =>
      _let(SwipeRule.goes(pulled: 1 - _left, speed: speed));

  void _let(bool leaves) {
    if (_swiping == null) return;
    _swiping = null;
    page.letGo(leaves: leaves);
  }

  @override
  bool handleStartBackGesture(PredictiveBackEvent backEvent) {
    if (backEvent.isButtonEvent || !_free) return false;
    _start();
    _follow(1 - backEvent.progress);
    return true;
  }

  @override
  void handleUpdateBackGestureProgress(PredictiveBackEvent backEvent) =>
      _follow(1 - backEvent.progress);

  @override
  void handleCommitBackGesture() => _let(true);

  @override
  void handleCancelBackGesture() => _let(false);

  @override
  Widget build(BuildContext context) => Stack(
    fit: StackFit.passthrough,
    children: [
      widget.child,
      if (widget.edge && !kIsWeb && !SwipeRule.systemHasEdges(context))
        PositionedDirectional(
          start: 0,
          top: 0,
          bottom: 0,
          width: math.max(
            SwipeRule.edge,
            Directionality.of(context) == TextDirection.rtl
                ? MediaQuery.paddingOf(context).right
                : MediaQuery.paddingOf(context).left,
          ),
          child: Listener(
            behavior: HitTestBehavior.translucent,
            onPointerDown: (touch) {
              if (_free) _drag.addPointer(touch);
            },
          ),
        ),
    ],
  );
}
