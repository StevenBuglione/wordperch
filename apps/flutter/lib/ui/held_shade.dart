import 'package:material_ui/material_ui.dart';

import 'cover_lift.dart';
import 'motion.dart';
import 'tones.dart';

class HeldShade extends StatefulWidget {
  const HeldShade(this.animation, {this.child, super.key});
  final Animation<double> animation;
  final Widget? child;

  @override
  State<HeldShade> createState() => HeldShadeState();
}

class HeldShadeState extends State<HeldShade>
    with SingleTickerProviderStateMixin {
  late final _dim = AnimationController(
    vsync: this,
    animationBehavior: AnimationBehavior.preserve,
  );
  bool _still = false, _opens = false, _closes = false;

  double get dim => _dim.value;
  double get shade => dim * LiftLook.shade(Tones.of(context));

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _still = MediaQuery.disableAnimationsOf(context);
    if (_opens) return;
    _opens = true;
    widget.animation.addStatusListener(_turned);
    _go(1, LiftLook.dims, LiftLook.dimming);
  }

  void _go(double to, Duration time, Curve curve) => _dim
      .animateTo(
        to,
        duration: _still ? crossfade : time,
        curve: _still ? Curves.linear : curve,
      )
      .ignore();

  void _turned(AnimationStatus status) {
    if (status != AnimationStatus.reverse || _closes) return;
    _closes = true;
    _go(0, LiftLook.clears, LiftLook.clearing);
  }

  @override
  void dispose() {
    widget.animation.removeStatusListener(_turned);
    _dim.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => GestureDetector(
    behavior: HitTestBehavior.opaque,
    excludeFromSemantics: true,
    onTap: () {
      if (ModalRoute.isCurrentOf(context) == true) Navigator.pop(context);
    },
    child: AnimatedBuilder(
      animation: _dim,
      child: widget.child,
      builder: (context, child) => ColoredBox(
        color: Color.fromRGBO(0, 0, 0, shade),
        child: child ?? const SizedBox.expand(),
      ),
    ),
  );
}
