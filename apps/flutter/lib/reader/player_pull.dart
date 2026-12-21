import 'dart:async';
import 'dart:ui' as ui;

import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoPageTransition;
import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/adaptive.dart';
import '../ui/glass_flight.dart';
import 'landscape_dock.dart';
import 'player_motion.dart';
import 'portrait_dock.dart';

class ReaderRoute<T> extends MaterialPageRoute<T> {
  ReaderRoute({
    required super.builder,
    required super.settings,
    required this.listening,
    required this.reduced,
    this.mobile = false,
    this.portraitDock = false,
    this.dockBounds,
    this.readingBounds,
    this.lifted,
    this.dockViewport,
    this.expanded,
    this.linkedPassage = false,
  });

  late final motion = PlayerMotion(() => _commitFrom ?? 0);
  double? _commitFrom;
  bool listening;
  bool docking = false;
  final bool mobile, portraitDock;

  @override
  bool canTransitionFrom(TransitionRoute<dynamic> previousRoute) =>
      !mobile && super.canTransitionFrom(previousRoute);

  final Rect? dockBounds, lifted, readingBounds;
  bool get timedDock =>
      portraitDock && dockBounds != null && lifted == null && !reduced;
  bool get openingDock =>
      timedDock &&
      !_interactive &&
      animation?.status == AnimationStatus.forward;

  Curve get jacketCurve =>
      timedDock ? DockOpening.jacket : PlayerMotion.opening;

  final Size? dockViewport;
  final VoidCallback? expanded;
  final bool linkedPassage;
  final bool reduced;
  bool dragging = false;
  bool _interactive = false;
  double? _jacketTravel;

  RectTween jacket(Rect? begin, Rect? end) {
    final origin = lifted ?? dockBounds;
    if (origin != null &&
        begin != null &&
        end != null &&
        animation?.status == AnimationStatus.forward) {
      _jacketTravel = (end.bottom - (begin.bottom - origin.top)).clamp(
        0.0,
        end.bottom,
      );
    }
    return RectTween(begin: begin, end: end);
  }

  double controlOffset(double distance, {required bool phone}) {
    if (expansionInset == 0) return 0;
    if (openingDock && _jacketTravel != null) {
      final time = animation!.value;
      final progress = DockOpening.jacket.transform(time);
      final sheet = DockOpening.sheet.transform(time);
      return dockBounds!.top * (sheet - progress) -
          _jacketTravel! * (1 - progress);
    }
    if (_jacketTravel != null && (phone || lifted != null)) {
      return -_jacketTravel! *
          (1 - PlayerMotion.opening.transform(animation!.value));
    }
    return -distance * expansionInset;
  }

  double get expansionInset {
    final status = animation?.status;
    if ((dockBounds == null && lifted == null) ||
        _interactive ||
        status != AnimationStatus.forward) {
      return 0;
    }
    final fraction = lifted == null || dockViewport == null
        ? 1.0
        : 1 -
              (lifted!.height - PortraitDock.height) /
                  (dockViewport!.height - PortraitDock.height);
    return (1 - jacketCurve.transform(animation!.value)) * fraction;
  }

  @override
  TickerFuture didPush() {
    final push = super.didPush();
    if (expanded case final done?) push.whenCompleteOrCancel(done);
    return push;
  }

  @override
  Duration get transitionDuration => reduced
      ? Duration.zero
      : timedDock
      ? DockOpening.duration
      : listening
      ? const Duration(milliseconds: 380)
      : super.transitionDuration;

  @override
  Duration get reverseTransitionDuration => reduced
      ? Duration.zero
      : listening
      ? const Duration(milliseconds: 320)
      : super.reverseTransitionDuration;

  void beginPull() {
    if (!isCurrent || controller == null) return;
    if (controller!.isAnimating && (!_interactive || _commitFrom != null)) {
      return;
    }
    controller!.stop();
    listening = true;
    dragging = true;
    _interactive = true;
    _commitFrom = null;
  }

  double get displacement => dragging && !reduced ? 1 - controller!.value : 0;

  void pull(double amount) {
    if (!dragging || !isCurrent || reduced) return;
    controller!.value = 1 - amount.clamp(0.0, .86);
  }

  void release(bool commit, VoidCallback minimize, {bool phone = false}) {
    if (!dragging) return;
    dragging = false;
    if (!isCurrent) return;
    if (commit) {
      _commitFrom = 1 - controller!.value;
      if (!reduced && phone) controller!.reverseDuration = motion.dismissal;
      minimize();
    } else if (!reduced) {
      unawaited(
        controller!
            .animateTo(
              1,
              duration: const Duration(milliseconds: 205),
              curve: Curves.easeOutCubic,
            )
            .then<void>((_) {
              if (!dragging) _interactive = false;
            }),
      );
    }
  }

  @override
  Widget buildTransitions(
    BuildContext context,
    Animation<double> animation,
    Animation<double> secondaryAnimation,
    Widget child,
  ) {
    if (reduced) return child;
    if (!listening) {
      final origin = readingBounds;
      if (origin != null &&
          portraitDock &&
          MediaQuery.sizeOf(context) == dockViewport) {
        final t = DockOpening.sheet.transform(animation.value);
        final rect = Rect.lerp(origin, Offset.zero & dockViewport!, t)!;
        return ClipRRect(
          clipper: PlayerBounds(rect, 24 * (1 - t)),
          child: Stack(
            fit: StackFit.expand,
            children: [
              if (t < 1) ColoredBox(color: Tones.of(context).raised),
              Transform.translate(
                offset: Offset(0, rect.top),
                child: Opacity(
                  opacity: const Interval(
                    .1,
                    .86,
                    curve: Curves.easeOut,
                  ).transform(t),
                  child: child,
                ),
              ),
            ],
          ),
        );
      }
      if (linkedPassage) {
        return CupertinoPageTransition(
          primaryRouteAnimation: animation,
          secondaryRouteAnimation: secondaryAnimation,
          linearTransition: false,
          child: child,
        );
      }
      return super.buildTransitions(
        context,
        animation,
        secondaryAnimation,
        child,
      );
    }
    final raw = 1 - animation.value;
    final size = MediaQuery.sizeOf(context);
    final bottom = MediaQuery.paddingOf(context).bottom;
    final d = displayOf(context);
    final phone = d.mobile;
    final wide = size.width >= 600;
    final h = phone
        ? PortraitDock.height
        : wide
        ? 62.0
        : 50.0;
    final w = (size.width - (phone ? PortraitDock.edge(size.width) * 2 : 40))
        .clamp(50.0, wide ? 690.0 : 440.0);
    final fallback = d.short
        ? LandscapeDock.bounds(context)
        : Rect.fromLTWH(
            (size.width - w) / 2,
            phone
                ? size.height -
                      PortraitDock.expanded -
                      bottom.clamp(10, double.infinity)
                : size.height - h - bottom - (wide ? 10 : 80),
            w,
            h,
          );
    final rising = animation.status == AnimationStatus.forward && !_interactive;
    final start = rising && lifted != null ? lifted : dockBounds;
    final target =
        start != null &&
            (dockViewport == null || dockViewport == size) &&
            start.right <= size.width &&
            start.bottom <= size.height
        ? start
        : fallback;
    final from = _commitFrom ?? 0;
    final follow = _interactive && _commitFrom == null;
    final phase = ((raw - from) / (1 - from)).clamp(0.0, 1.0);
    final hiding =
        phone &&
        !follow &&
        !docking &&
        animation.status == AnimationStatus.reverse;
    final t = follow
        ? 0.0
        : openingDock
        ? 1 - DockOpening.sheet.transform(animation.value)
        : animation.status == AnimationStatus.forward
        ? 1 -
              (phone ? PlayerMotion.opening : Curves.easeOutCubic).transform(
                animation.value,
              )
        : phone
        ? 1 - motion.transform(animation.value)
        : Curves.easeOutCubic.transform(phase);
    final frame = Offset.zero & size;
    final rect = Rect.lerp(
      frame.translate(0, size.height * (follow ? raw : from)),
      hiding ? frame.translate(0, size.height) : target,
      t,
    )!;
    final radius = (rect.top * .22)
        .clamp(0.0, 38.0)
        .clamp(0.0, rect.height / 2);
    final transparent =
        !AccessScope.opaque(context) && !MediaQuery.highContrastOf(context);
    final content = hiding
        ? 1.0
        : openingDock
        ? const Interval(.05, .58, curve: Curves.easeInOut).transform(1 - t)
        : 1 -
              (phone
                      ? const Interval(.31, .89, curve: Curves.easeInOut)
                      : const Interval(.06, .82, curve: Curves.easeInOut))
                  .transform(rising && lifted != null ? expansionInset : t);
    final frost = phone ? 1 - const Interval(.72, .99).transform(t) : 1.0;
    final color = Tones.of(context).raised;
    final ios = phone && !kIsWeb && defaultTargetPlatform == TargetPlatform.iOS;
    final sheet = ClipRRect(
      clipper: PlayerBounds(rect, radius),
      child: Stack(
        fit: StackFit.expand,
        children: [
          if (t > 0 && content < 1 && frost > 0)
            if (transparent && !ios)
              BackdropFilter(
                filter: ui.ImageFilter.blur(
                  sigmaX: 17 * frost,
                  sigmaY: 17 * frost,
                ),
                child: ColoredBox(color: color.withValues(alpha: .43 * frost)),
              )
            else
              ColoredBox(
                color: color.withValues(
                  alpha: transparent ? .64 * frost : frost,
                ),
              ),
          Transform.translate(
            key: const ValueKey('listening-surface'),
            offset: Offset(0, rect.top),
            child: Opacity(
              opacity: content,
              child: ios ? GlassFlight(moving: raw > 0, child: child) : child,
            ),
          ),
        ],
      ),
    );
    if (!phone) return sheet;
    return Stack(
      fit: StackFit.expand,
      children: [
        Positioned(
          left: 0,
          right: 0,
          top: 0,
          height: rect.width == size.width ? rect.top + radius : size.height,
          child: ColoredBox(
            color: Colors.black.withValues(alpha: .22 * (1 - raw)),
          ),
        ),
        sheet,
      ],
    );
  }
}

class PlayerPull extends StatefulWidget {
  const PlayerPull({required this.minimize, required this.child, super.key});
  final VoidCallback minimize;
  final Widget child;
  @override
  State<PlayerPull> createState() => _PlayerPull();
}

class _PlayerPull extends State<PlayerPull> {
  double distance = 0;
  @override
  Widget build(BuildContext context) {
    final route = ModalRoute.of(context);
    if (route is! ReaderRoute<Object?>) return widget.child;
    final height = MediaQuery.sizeOf(context).height;
    final d = displayOf(context);
    return GestureDetector(
      behavior: HitTestBehavior.translucent,
      onVerticalDragStart: (_) {
        route.beginPull();
        distance = route.displacement * height;
      },
      onVerticalDragUpdate: (event) {
        distance = (distance + event.delta.dy).clamp(0.0, height);
        route.pull(distance / height);
      },
      onVerticalDragEnd: (event) {
        final speed = event.primaryVelocity ?? 0;
        route.release(
          speed > 720 || speed > -160 && distance > height * .21,
          widget.minimize,
          phone: d.mobile,
        );
      },
      onVerticalDragCancel: () => route.release(false, widget.minimize),
      child: Listener(
        behavior: HitTestBehavior.translucent,
        onPointerCancel: (_) => route.release(false, widget.minimize),
        child: widget.child,
      ),
    );
  }
}
