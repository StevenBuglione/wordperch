import 'dart:math' as math;
import 'dart:ui';

import 'package:material_ui/material_ui.dart';

import 'adaptive.dart';
import 'glass_surface.dart';
import 'growing_glass.dart';
import 'haptics.dart';
import 'menu_placement.dart';
import 'menu_pull.dart';
import 'motion.dart';
import 'tokens.dart';

class MenuRoute<T> extends RawDialogRoute<T> {
  MenuRoute({
    required super.pageBuilder,
    required super.barrierLabel,
    required super.barrierColor,
    required this.opening,
    required this.closing,
  }) : super(
         barrierDismissible: true,
         transitionDuration: opening,
         transitionBuilder: (_, _, _, child) => child,
       );
  final Duration opening, closing;

  @override
  Duration get reverseTransitionDuration => closing;
}

Future<T?> openMenu<T>(
  BuildContext context, {
  required RoutePageBuilder page,
  required String dismiss,
  required Color barrier,
}) {
  final phone = displayOf(context).mobile;
  final still = MediaQuery.disableAnimationsOf(context);
  final usual = motion(context, 340);
  if (phone) Haptics.press();
  return Navigator.of(context).push(
    MenuRoute<T>(
      pageBuilder: page,
      barrierLabel: dismiss,
      barrierColor: barrier,
      opening: !phone
          ? usual
          : still
          ? crossfade
          : SpringCurve.grow.time,
      closing: !phone
          ? usual
          : still
          ? crossfade
          : SpringCurve.shrink.time,
    ),
  );
}

class GrowingMenu extends StatefulWidget {
  const GrowingMenu(
    this.animation,
    this.start, {
    required this.child,
    super.key,
  });
  final Animation<double> animation;
  final MenuStart start;
  final Widget child;

  @override
  State<GrowingMenu> createState() => _GrowingMenuState();
}

class _GrowingMenuState extends State<GrowingMenu> {
  late CurvedAnimation _grown = _follow();

  CurvedAnimation _follow() => CurvedAnimation(
    parent: widget.animation,
    curve: SpringCurve.grow,
    reverseCurve: SpringCurve.shrink.flipped,
  );

  @override
  void didUpdateWidget(GrowingMenu old) {
    super.didUpdateWidget(old);
    if (old.animation == widget.animation) return;
    _grown.dispose();
    _grown = _follow();
  }

  @override
  void dispose() {
    _grown.dispose();
    super.dispose();
  }

  Rect _button(Size size) {
    const seed = UiSize.iconButton;
    final button = widget.start.button;
    if (button.longestSide <= 2.5 * seed) return button;
    final half = math.min(seed, button.shortestSide) / 2;
    final inner = button.deflate(half);
    final middle = size.center(Offset.zero);
    return Rect.fromCircle(
      center: Offset(
        middle.dx.clamp(inner.left, math.max(inner.left, inner.right)),
        middle.dy.clamp(inner.top, math.max(inner.top, inner.bottom)),
      ),
      radius: half,
    );
  }

  RRect _shape(Size size, double grown) {
    final button = _button(size);
    final area = Rect.lerp(button, Offset.zero & size, grown)!;
    return RRect.fromRectAndRadius(
      area,
      Radius.circular(
        lerpDouble(button.shortestSide / 2, UiCorner.menu, grown.clamp(0, 1))!,
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final still = MediaQuery.disableAnimationsOf(context);
    double grown() => still ? 1 : _grown.value;
    return MenuPull(
      child: GrowingGlass.sized(
        motion: widget.animation,
        shape: (size) => _shape(size, grown()),
        presence: still ? () => widget.animation.value : null,
        child: FadeTransition(
          opacity: still
              ? widget.animation
              : widget.animation.drive(
                  CurveTween(curve: const Interval(.06, .42)),
                ),
          child: Flow(
            clipBehavior: Clip.none,
            delegate: _Inside(widget.animation, _shape, grown),
            children: [OnGlass(child: widget.child)],
          ),
        ),
      ),
    );
  }
}

class _Inside extends FlowDelegate {
  const _Inside(Listenable motion, this.shape, this.grown)
    : super(repaint: motion);
  final RRect Function(Size size, double grown) shape;
  final ValueGetter<double> grown;

  @override
  void paintChildren(FlowPaintingContext context) {
    final size = context.size, by = grown();
    final middle = shape(size, by).center, scale = lerpDouble(.8, 1, by)!;
    context.paintChild(
      0,
      transform: Matrix4.identity()
        ..translateByDouble(
          middle.dx - size.width / 2 * scale,
          middle.dy - size.height / 2 * scale,
          0,
          1,
        )
        ..scaleByDouble(scale, scale, 1, 1),
    );
  }

  @override
  bool shouldRepaint(_Inside old) => true;
}
