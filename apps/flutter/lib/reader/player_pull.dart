import 'dart:async';
import 'dart:ui' as ui;

import 'package:flutter/cupertino.dart' show CupertinoPageTransition;
import 'package:flutter/material.dart';

import '../kit.dart';

class ReaderRoute<T> extends MaterialPageRoute<T> {
  ReaderRoute({
    required super.builder,
    required super.settings,
    required this.listening,
    required this.reduced,
    this.dockBounds,
    this.linkedPassage = false,
  });

  bool listening;
  final Rect? dockBounds;
  final bool linkedPassage;
  final bool reduced;
  bool dragging = false;
  bool _interactive = false;
  double? _commitFrom;

  @override
  Duration get transitionDuration => reduced
      ? Duration.zero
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

  void release(bool commit, VoidCallback minimize) {
    if (!dragging) return;
    dragging = false;
    if (!isCurrent) return;
    if (commit) {
      _commitFrom = 1 - controller!.value;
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
    final wide = size.width >= 600;
    final h = wide ? 62.0 : 50.0;
    final w = (size.width - 40).clamp(50.0, wide ? 690.0 : 440.0);
    final fallback = Rect.fromLTWH(
      (size.width - w) / 2,
      size.height - h - bottom - (wide ? 10 : 80),
      w,
      h,
    );
    final start = dockBounds;
    final target =
        start != null &&
            start.right <= size.width &&
            start.bottom <= size.height
        ? start
        : fallback;
    final from = _commitFrom ?? 0;
    final follow = _interactive && _commitFrom == null;
    final phase = ((raw - from) / (1 - from)).clamp(0.0, 1.0);
    final t = follow
        ? 0.0
        : animation.status == AnimationStatus.forward
        ? 1 - Curves.easeOutCubic.transform(animation.value)
        : Curves.easeOutCubic.transform(phase);
    final frame = Offset.zero & size;
    final rect = Rect.lerp(
      frame.translate(0, size.height * (follow ? raw : from)),
      target,
      t,
    )!;
    final radius = (rect.top * .22)
        .clamp(0.0, 38.0)
        .clamp(0.0, rect.height / 2);
    final transparent =
        !AccessScope.opaque(context) && !MediaQuery.highContrastOf(context);
    final content =
        1 - const Interval(.06, .82, curve: Curves.easeInOut).transform(t);
    final color = Tones.of(context).raised;
    return ClipRRect(
      clipper: _PlayerBounds(rect, radius),
      child: Stack(
        fit: StackFit.expand,
        children: [
          if (t > 0 && content < 1)
            if (transparent)
              BackdropFilter(
                filter: ui.ImageFilter.blur(sigmaX: 17, sigmaY: 17),
                child: ColoredBox(color: color.withValues(alpha: .43)),
              )
            else
              ColoredBox(color: color),
          Transform.translate(
            key: const ValueKey('listening-surface'),
            offset: Offset(0, rect.top),
            child: Opacity(opacity: content, child: child),
          ),
        ],
      ),
    );
  }
}

class _PlayerBounds extends CustomClipper<RRect> {
  const _PlayerBounds(this.rect, this.radius);
  final Rect rect;
  final double radius;
  @override
  RRect getClip(Size size) =>
      RRect.fromRectAndRadius(rect, Radius.circular(radius));
  @override
  bool shouldReclip(_PlayerBounds old) =>
      rect != old.rect || radius != old.radius;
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
