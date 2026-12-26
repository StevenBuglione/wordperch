import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/physics.dart';
import 'package:flutter/widgets.dart';

import 'heading.dart';

typedef RiseFace = Widget Function(BuildContext context, double amount);
typedef RiseUnder = Widget Function(double amount, {required bool leaning});

class Rise extends StatefulWidget {
  const Rise(
    this.up, {
    required this.face,
    this.under,
    this.by = 1.08,
    this.tilt = 0,
    super.key,
  });
  final bool up;
  final double by, tilt;
  final RiseFace face;
  final RiseUnder? under;

  @override
  State<Rise> createState() => _RiseState();
}

class _RiseState extends State<Rise>
    with TickerProviderStateMixin
    implements Nudged {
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
  static const _reach = 9.0;

  late final _amount = AnimationController.unbounded(
    vsync: this,
    value: widget.up ? 1 : 0,
  );
  late final _lean = AnimationController.unbounded(vsync: this);
  late final _shift = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 260),
  );
  Offset _way = Offset.zero, _pushed = Offset.zero;

  bool get _still => MediaQuery.disableAnimationsOf(context);

  @override
  void initState() {
    super.initState();
    if (widget.up) Heading.standing = this;
  }

  @override
  void didUpdateWidget(Rise old) {
    super.didUpdateWidget(old);
    if (old.up == widget.up) return;
    if (widget.up) {
      Heading.standing = this;
    } else if (Heading.standing == this) {
      Heading.standing = null;
    }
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
  void nudge(Offset way) {
    if (!mounted || !widget.up || _still) return;
    _pushed = way;
    unawaited(_shift.forward(from: 0));
  }

  @override
  void dispose() {
    if (Heading.standing == this) Heading.standing = null;
    _amount.dispose();
    _lean.dispose();
    _shift.dispose();
    super.dispose();
  }

  double get _tilted {
    final lean = _lean.value * widget.tilt;
    return lean.abs() > .0004 ? lean : 0;
  }

  Matrix4 _place(double lean) {
    final amount = _amount.value;
    final scale = 1 + (widget.by - 1) * amount;
    final push = _shift.isAnimating
        ? _pushed * (_reach * math.sin(_shift.value * math.pi))
        : Offset.zero;
    final place = Matrix4.identity();
    if (lean != 0) {
      place
        ..setEntry(3, 2, .0011)
        ..rotateY(_way.dx * lean)
        ..rotateX(-_way.dy * lean);
    }
    return Matrix4.translationValues(push.dx, push.dy, 0)
      ..multiply(place)
      ..scaleByDouble(scale, scale, 1, 1);
  }

  @override
  Widget build(BuildContext context) => AnimatedBuilder(
    animation: Listenable.merge([_amount, _lean, _shift]),
    builder: (context, _) {
      final amount = _amount.value.clamp(0.0, 1.0), lean = _tilted;
      final face = Transform(
        alignment: Alignment.center,
        transform: _place(lean),
        child: widget.face(context, amount),
      );
      final under = widget.under;
      if (under == null) return face;
      return Stack(
        fit: StackFit.passthrough,
        clipBehavior: Clip.none,
        children: [
          Positioned.fill(
            child: Transform(
              alignment: Alignment.center,
              transform: _place(0),
              child: under(amount, leaning: lean != 0),
            ),
          ),
          face,
        ],
      );
    },
  );
}
