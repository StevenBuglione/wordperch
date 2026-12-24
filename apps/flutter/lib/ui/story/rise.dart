import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../motion.dart';
import '../tokens.dart';
import 'look.dart';

class ThreadHero extends StatelessWidget {
  const ThreadHero({required this.child, super.key});
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context);
    return Hero(
      tag: 'story-thread',
      flightShuttleBuilder: (_, _, _, _, to) => look.carry(
        OverflowBox(
          minHeight: 58,
          maxHeight: 58,
          child: (to.widget as Hero).child,
        ),
      ),
      child: child,
    );
  }
}

class StoryRise<T> extends PageRoute<T> {
  StoryRise({
    required this.from,
    required this.shade,
    required this.page,
    required this.still,
  });
  final Rect Function() from;
  final Color shade;
  final WidgetBuilder page;
  final bool still;

  @override
  Color? get barrierColor => null;
  @override
  String? get barrierLabel => null;
  @override
  bool get maintainState => true;
  @override
  bool get opaque => true;
  @override
  Duration get transitionDuration =>
      still ? const Duration(milliseconds: 160) : SpringCurve.sheet.time;

  @override
  Widget buildPage(
    BuildContext context,
    Animation<double> animation,
    Animation<double> secondaryAnimation,
  ) => page(context);

  @override
  Widget buildTransitions(
    BuildContext context,
    Animation<double> animation,
    Animation<double> secondaryAnimation,
    Widget child,
  ) {
    if (still) return FadeTransition(opacity: animation, child: child);
    final way = CurvedAnimation(parent: animation, curve: SpringCurve.sheet);
    return AnimatedBuilder(
      animation: way,
      child: child,
      builder: (context, child) {
        final whole = Offset.zero & MediaQuery.sizeOf(context);
        final t = way.value.clamp(0.0, 1.0);
        final box = Rect.lerp(from(), whole, t)!;
        final corner = ui.lerpDouble(UiCorner.group, UiCorner.floating, t)!;
        return ClipRRect(
          clipper: _Window(box, t >= .999 ? 0 : corner),
          child: ColoredBox(
            color: shade,
            child: Opacity(
              opacity: const Interval(.12, .6).transform(t),
              child: Transform.translate(
                offset: Offset(0, box.top * .4),
                child: child,
              ),
            ),
          ),
        );
      },
    );
  }
}

class _Window extends CustomClipper<RRect> {
  _Window(this.box, this.corner);
  final Rect box;
  final double corner;

  @override
  RRect getClip(Size size) =>
      RRect.fromRectAndRadius(box, Radius.circular(corner));

  @override
  bool shouldReclip(_Window old) => old.box != box || old.corner != corner;
}
