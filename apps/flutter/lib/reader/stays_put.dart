import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

class StaysPut extends SingleChildRenderObjectWidget {
  const StaysPut(
    this.moving, {
    required this.page,
    required this.screen,
    required super.child,
    super.key,
  });

  final Listenable moving;
  final GlobalKey page, screen;

  @override
  RenderObject createRenderObject(BuildContext context) =>
      _StaysPut(moving, page, screen);

  @override
  void updateRenderObject(BuildContext context, RenderObject renderObject) =>
      (renderObject as _StaysPut)
        ..moving = moving
        ..page = page
        ..screen = screen;
}

class _StaysPut extends RenderProxyBox {
  _StaysPut(this._moving, this.page, this.screen);
  GlobalKey page, screen;

  Listenable _moving;
  set moving(Listenable next) {
    if (next == _moving) return;
    if (attached) _moving.removeListener(markNeedsPaint);
    _moving = next;
    if (attached) _moving.addListener(markNeedsPaint);
  }

  @override
  void attach(PipelineOwner owner) {
    super.attach(owner);
    _moving.addListener(markNeedsPaint);
  }

  @override
  void detach() {
    _moving.removeListener(markNeedsPaint);
    super.detach();
  }

  Matrix4? get _back {
    final inner = page.currentContext?.findRenderObject();
    final outer = screen.currentContext?.findRenderObject();
    if (inner == null || outer == null) return null;
    final moved = inner.getTransformTo(outer);
    if (moved.isIdentity() || moved.invert() == 0) return null;
    final here = getTransformTo(inner);
    final away = here.clone();
    if (away.invert() == 0) return null;
    return away
      ..multiply(moved)
      ..multiply(here);
  }

  @override
  void applyPaintTransform(RenderBox child, Matrix4 transform) {
    if (_back case final back?) transform.multiply(back);
  }

  @override
  bool hitTestChildren(BoxHitTestResult result, {required Offset position}) =>
      result.addWithPaintTransform(
        transform: _back,
        position: position,
        hitTest: (result, position) =>
            super.hitTestChildren(result, position: position),
      );

  @override
  void paint(PaintingContext context, Offset offset) {
    final back = _back;
    if (back == null) {
      layer = null;
      return super.paint(context, offset);
    }
    layer = context.pushTransform(
      needsCompositing,
      offset,
      back,
      super.paint,
      oldLayer: layer as TransformLayer?,
    );
  }
}
