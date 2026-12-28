import 'dart:async';

import 'package:flutter/physics.dart';
import 'package:material_ui/material_ui.dart';

import '../hand_speed.dart';
import '../haptics.dart';
import '../motion.dart';
import '../tokens.dart';
import 'look.dart';

class TurnedLeaf extends StatefulWidget {
  const TurnedLeaf({
    required this.child,
    required this.gone,
    this.arrives = false,
    super.key,
  });
  final Widget child;
  final bool arrives;
  final VoidCallback gone;

  @override
  State<TurnedLeaf> createState() => TurnedLeafState();
}

class TurnedLeafState extends State<TurnedLeaf>
    with SingleTickerProviderStateMixin {
  late final _away = AnimationController.unbounded(
    vsync: this,
    value: widget.arrives ? 1 : 0,
  );
  bool _going = false;

  double get _wide => MediaQuery.sizeOf(context).width + 40;

  @override
  void initState() {
    super.initState();
    if (!widget.arrives) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && !_going) unawaited(_run(0, 0));
    });
  }

  @override
  void dispose() {
    _away.dispose();
    super.dispose();
  }

  void turn([double speed = 0]) {
    if (_going) return;
    _going = true;
    Haptics.selection();
    unawaited(_run(1, speed).whenComplete(widget.gone));
  }

  TickerFuture _run(double to, double speed) =>
      MediaQuery.disableAnimationsOf(context)
      ? _away.animateTo(to, duration: crossfade)
      : _away.animateWith(
          SpringSimulation(UiSpring.turn, _away.value, to, speed)
            ..tolerance = const Tolerance(distance: .002, velocity: .02),
        );

  void _drop(DragEndDetails drag) {
    final speed = -(drag.primaryVelocity ?? 0) / _wide;
    if (speed > .8 || _away.value > .3 && speed > -.4) return turn(speed);
    unawaited(_run(0, speed));
  }

  @override
  Widget build(BuildContext context) {
    final still = MediaQuery.disableAnimationsOf(context);
    return HandDetector(
      behavior: HitTestBehavior.opaque,
      onHorizontalDragUpdate: _going
          ? null
          : (drag) => _away.value = (_away.value - drag.primaryDelta! / _wide)
                .clamp(-.04, 1),
      onHorizontalDragEnd: _going ? null : _drop,
      child: AnimatedBuilder(
        animation: _away,
        child: const _Sheet(),
        builder: (context, sheet) => still
            ? Opacity(
                opacity: (1 - _away.value).clamp(0, 1),
                child: _page(sheet!),
              )
            : Transform.translate(
                offset: Offset(-_wide * _away.value, 0),
                child: _page(sheet!),
              ),
      ),
    );
  }

  Widget _page(Widget sheet) => Stack(
    children: [
      Positioned.fill(child: sheet),
      widget.child,
    ],
  );
}

class _Sheet extends StatelessWidget {
  const _Sheet();

  @override
  Widget build(BuildContext context) {
    final look = context.dependOnInheritedWidgetOfExactType<LeafLook>();
    return DecoratedBox(
      decoration: BoxDecoration(
        color: look?.card,
        borderRadius: BorderRadius.circular(UiCorner.group),
        boxShadow: const [
          BoxShadow(
            color: Color(0x40000000),
            blurRadius: 30,
            offset: Offset(0, 10),
          ),
        ],
      ),
    );
  }
}
