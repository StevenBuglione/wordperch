import 'dart:async';

import 'package:flutter/material.dart';

class ReaderRoute<T> extends MaterialPageRoute<T> {
  ReaderRoute({
    required super.builder,
    required super.settings,
    required this.listening,
    required this.reduced,
    this.dockBounds,
  });

  bool listening;
  final Rect? dockBounds;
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
    if (!isCurrent || controller == null || controller!.isAnimating) return;
    listening = true;
    dragging = true;
    _interactive = true;
    _commitFrom = null;
  }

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
        controller!.animateTo(
          1,
          duration: const Duration(milliseconds: 205),
          curve: Curves.easeOutCubic,
        ),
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
    final shift = follow ? raw : from * (1 - t);
    final frame = Offset.zero & size;
    final rect = Rect.lerp(
      frame.translate(0, size.height * (follow ? raw : from)),
      target,
      t,
    )!;
    final radius = (raw * 140).clamp(0.0, 36.0);
    return ClipRRect(
      clipper: _PlayerBounds(rect, radius),
      child: FractionalTranslation(translation: Offset(0, shift), child: child),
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
        distance = 0;
        route.beginPull();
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
      child: widget.child,
    );
  }
}
