import 'dart:async';

import 'package:flutter/physics.dart';
import 'package:flutter/widgets.dart';

import 'heading.dart';

typedef RiseFace = Widget Function(BuildContext context, double amount);

class Rise extends StatefulWidget {
  const Rise(
    this.up, {
    required this.face,
    this.by = 1.08,
    this.tilt = 0,
    super.key,
  });
  final bool up;
  final double by, tilt;
  final RiseFace face;

  @override
  State<Rise> createState() => _RiseState();
}

class _RiseState extends State<Rise> with TickerProviderStateMixin {
  static final _lift = SpringDescription.withDampingRatio(
    mass: 1,
    stiffness: 420,
    ratio: .82,
  );
  static final _sway = SpringDescription.withDampingRatio(
    mass: 1,
    stiffness: 120,
    ratio: .72,
  );

  late final _amount = AnimationController.unbounded(
    vsync: this,
    value: widget.up ? 1 : 0,
  );
  late final _lean = AnimationController.unbounded(vsync: this);
  Offset _way = Offset.zero;

  bool get _still => MediaQuery.disableAnimationsOf(context);

  @override
  void didUpdateWidget(Rise old) {
    super.didUpdateWidget(old);
    if (old.up == widget.up) return;
    final end = widget.up ? 1.0 : 0.0;
    if (_still) {
      _amount.value = end;
      _lean.value = 0;
      return;
    }
    unawaited(
      _amount.animateWith(
        SpringSimulation(
          _lift,
          _amount.value,
          end,
          _amount.velocity,
          snapToEnd: true,
        ),
      ),
    );
    final way = Heading.way;
    if (widget.tilt == 0) return;
    if (widget.up) _way = way;
    unawaited(
      _lean.animateWith(
        SpringSimulation(
          _sway,
          _lean.value,
          0,
          widget.up && way != Offset.zero ? 14 : 0,
          snapToEnd: true,
        ),
      ),
    );
  }

  @override
  void dispose() {
    _amount.dispose();
    _lean.dispose();
    super.dispose();
  }

  Matrix4 _place() {
    final amount = _amount.value;
    final scale = 1 + (widget.by - 1) * amount;
    final lean = _lean.value * widget.tilt;
    final place = Matrix4.identity();
    if (lean.abs() > .0004) {
      place
        ..setEntry(3, 2, .0011)
        ..rotateY(_way.dx * lean)
        ..rotateX(-_way.dy * lean);
    }
    return place..scaleByDouble(scale, scale, 1, 1);
  }

  @override
  Widget build(BuildContext context) => AnimatedBuilder(
    animation: Listenable.merge([_amount, _lean]),
    builder: (context, _) => Transform(
      alignment: Alignment.center,
      transform: _place(),
      child: widget.face(context, _amount.value.clamp(0, 1)),
    ),
  );
}
