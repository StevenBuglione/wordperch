import 'dart:math' as math;
import 'dart:ui';

import 'package:flutter/rendering.dart';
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
  MenuSource? source,
}) {
  final phone = displayOf(context).mobile;
  final still = MediaQuery.disableAnimationsOf(context);
  final usual = motion(context, 340);
  if (phone) Haptics.press();
  final route = MenuRoute<T>(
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
  );
  final chosen = Navigator.of(context).push(route);
  if (route.animation case final shown?) {
    source?.become(shown, route.completed);
  }
  return chosen;
}

class GrowingMenu extends StatefulWidget {
  const GrowingMenu(
    this.animation,
    this.start, {
    required this.child,
    this.merged = false,
    super.key,
  });
  final bool merged;
  final Animation<double> animation;
  final MenuStart start;
  final Widget child;

  @override
  State<GrowingMenu> createState() => _GrowingMenuState();
}

class _GrowingMenuState extends State<GrowingMenu> {
  late MenuGrowth _grown = MenuGrowth(widget.animation);
  late CurvedAnimation _words = _appear();

  CurvedAnimation _appear() => CurvedAnimation(
    parent: widget.animation,
    curve: const Interval(.08, .45),
    reverseCurve: const Interval(.7, 1),
  );

  @override
  void didUpdateWidget(GrowingMenu old) {
    super.didUpdateWidget(old);
    if (old.animation == widget.animation) return;
    _grown.dispose();
    _words.dispose();
    _grown = MenuGrowth(widget.animation);
    _words = _appear();
  }

  @override
  void dispose() {
    _grown.dispose();
    _words.dispose();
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
        presence: () => still
            ? widget.animation.value
            : widget.merged && _grown.home
            ? 0
            : 1,
        child: FadeTransition(
          opacity: still ? widget.animation : _words,
          child: _Inside(
            motion: widget.animation,
            shape: _shape,
            grown: grown,
            child: OnGlass(child: widget.child),
          ),
        ),
      ),
    );
  }
}

class _Inside extends SingleChildRenderObjectWidget {
  const _Inside({
    required this.motion,
    required this.shape,
    required this.grown,
    required super.child,
  });
  final Listenable motion;
  final RRect Function(Size size, double grown) shape;
  final ValueGetter<double> grown;

  @override
  _RenderInside createRenderObject(BuildContext context) =>
      _RenderInside(motion, shape, grown);

  @override
  void updateRenderObject(BuildContext context, _RenderInside renderObject) =>
      renderObject
        ..motion = motion
        ..shape = shape
        ..grown = grown;
}

class _RenderInside extends RenderProxyBox {
  _RenderInside(this._motion, this.shape, this._grown);
  RRect Function(Size size, double grown) shape;

  Listenable _motion;
  set motion(Listenable value) {
    if (value == _motion) return;
    if (attached) _motion.removeListener(markNeedsPaint);
    _motion = value;
    if (attached) _motion.addListener(markNeedsPaint);
    markNeedsPaint();
  }

  ValueGetter<double> _grown;
  set grown(ValueGetter<double> value) {
    _grown = value;
    markNeedsPaint();
  }

  Matrix4 get _place {
    final by = _grown();
    final glass = shape(size, by), middle = glass.center;
    final scale = (glass.width / size.width).clamp(.4, 1.1);
    return Matrix4.identity()
      ..translateByDouble(
        middle.dx - size.width / 2 * scale,
        middle.dy - size.height / 2 * scale,
        0,
        1,
      )
      ..scaleByDouble(scale, scale, 1, 1);
  }

  @override
  void attach(PipelineOwner owner) {
    super.attach(owner);
    _motion.addListener(markNeedsPaint);
  }

  @override
  void detach() {
    _motion.removeListener(markNeedsPaint);
    super.detach();
  }

  @override
  void applyPaintTransform(RenderBox child, Matrix4 transform) =>
      transform.multiply(_place);

  @override
  bool hitTestChildren(BoxHitTestResult result, {required Offset position}) =>
      result.addWithPaintTransform(
        transform: _place,
        position: position,
        hitTest: (result, position) =>
            super.hitTestChildren(result, position: position),
      );

  @override
  void paint(PaintingContext context, Offset offset) =>
      layer = context.pushTransform(
        needsCompositing,
        offset,
        _place,
        super.paint,
        oldLayer: layer as TransformLayer?,
      );
}
