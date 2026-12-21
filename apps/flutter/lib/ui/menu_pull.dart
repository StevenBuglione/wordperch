import 'dart:math' as math;
import 'package:material_ui/material_ui.dart';

import 'motion.dart';

class MenuPull extends StatefulWidget {
  const MenuPull({required this.child, this.onDismiss, super.key});
  final Widget child;
  final VoidCallback? onDismiss;

  @override
  State<MenuPull> createState() => _MenuPullState();
}

class _MenuPullState extends State<MenuPull> {
  final scroll = ScrollController();
  int? pointer;
  Offset? start;
  Duration time = Duration.zero;
  double drag = 0;
  bool returning = false;

  @override
  void dispose() {
    scroll.dispose();
    super.dispose();
  }

  void down(PointerDownEvent e) {
    if (pointer != null ||
        scroll.positions.any(
          (p) => p.hasContentDimensions && p.extentBefore > 0,
        )) {
      return;
    }
    pointer = e.pointer;
    time = e.timeStamp;
    start = e.position;
  }

  void move(PointerMoveEvent e) {
    if (e.pointer != pointer) return;
    final travel = e.position - start!;
    if (drag == 0 &&
        (travel.dy < -8 ||
            travel.dx.abs() > 12 && travel.dx.abs() > travel.dy)) {
      reset();
      return;
    }
    if (drag == 0 && travel.dy < 12) return;
    setState(() {
      returning = false;
      drag = math.max(0, travel.dy);
    });
  }

  void reset() {
    pointer = null;
    start = null;
    if (drag > 0) {
      setState(() {
        returning = true;
        drag = 0;
      });
    }
  }

  void up(PointerUpEvent e) {
    if (e.pointer != pointer) return;
    final elapsed = math.max(1, (e.timeStamp - time).inMilliseconds);
    final dismiss = drag > 52 || drag > 20 && drag / elapsed > .78;
    reset();
    if (dismiss && ModalRoute.isCurrentOf(context) == true) {
      if (widget.onDismiss case final dismiss?) {
        dismiss();
      } else {
        Navigator.of(context).pop();
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final pull = MediaQuery.disableAnimationsOf(context)
        ? 0.0
        : math.min(32.0, drag * .28);
    return Listener(
      behavior: HitTestBehavior.opaque,
      onPointerDown: down,
      onPointerMove: move,
      onPointerCancel: (e) {
        if (e.pointer == pointer) reset();
      },
      onPointerUp: up,
      child: AnimatedContainer(
        duration: returning ? motion(context, 185) : Duration.zero,
        curve: curve,
        transform: Matrix4.translationValues(0, pull, 0),
        child: PrimaryScrollController(controller: scroll, child: widget.child),
      ),
    );
  }
}
