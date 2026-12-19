import 'dart:async';

import 'package:flutter/material.dart';

class ReaderRoute<T> extends MaterialPageRoute<T> {
  ReaderRoute({
    required super.builder,
    required super.settings,
    required this.listening,
    required this.reduced,
  });

  bool listening;
  final bool reduced;
  bool dragging = false;
  bool _interactive = false;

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
    final delta = _interactive
        ? raw
        : animation.status == AnimationStatus.forward
        ? raw * raw
        : raw;
    if (delta == 0) return child;
    return FractionalTranslation(
      translation: Offset(0, delta),
      child: Transform.scale(
        scale: 1 - .32 * delta,
        alignment: Alignment.topCenter,
        child: ClipRRect(
          borderRadius: BorderRadius.circular((delta * 140).clamp(0, 42)),
          child: child,
        ),
      ),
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
