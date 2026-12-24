import 'package:flutter/rendering.dart';
import 'package:material_ui/material_ui.dart';

import '../domain/glass_press.dart';
import 'motion.dart';

abstract class GlassGive {
  Listenable get motion;
  bool get rests;
  Rect place(Rect rest);

  Rect carry(Rect rest, Rect part) {
    if (rests) return part;
    final now = place(rest);
    final wide = now.width / rest.width, high = now.height / rest.height;
    return Rect.fromLTWH(
      now.left + (part.left - rest.left) * wide,
      now.top + (part.top - rest.top) * high,
      part.width * wide,
      part.height * high,
    );
  }
}

class GlassHold extends GlassGive {
  GlassHold(TickerProvider ticker, {this.finishes = false})
    : _lift = AnimationController.unbounded(vsync: ticker),
      _across = AnimationController.unbounded(vsync: ticker),
      _down = AnimationController.unbounded(vsync: ticker) {
    if (finishes) _lift.addListener(_risen);
  }

  final bool finishes;
  final AnimationController _lift, _across, _down;
  @override
  late final Listenable motion = Listenable.merge([_lift, _across, _down]);
  int? _pointer;
  bool _letGo = false;
  Offset _from = Offset.zero;

  @override
  bool get rests => _lift.value == 0 && _across.value == 0 && _down.value == 0;

  void press(PointerDownEvent event, {required bool still}) {
    if (_pointer != null) return;
    _pointer = event.pointer;
    _from = event.position;
    _letGo = false;
    if (!still) _lift.spring(1, UiSpring.touch, still: false);
  }

  void move(PointerMoveEvent event, {required bool still}) {
    if (event.pointer != _pointer || still) return;
    _pull(event.position - _from, UiSpring.touch);
  }

  void release(PointerEvent event) {
    if (event.pointer != _pointer) return;
    _pointer = null;
    if (rests && !_lift.isAnimating) return;
    _pull(Offset.zero, UiSpring.release);
    if (finishes && !_lift.peaked) {
      _letGo = true;
    } else {
      _lift.spring(0, UiSpring.release, still: false);
    }
  }

  void _risen() {
    if (!_letGo || !_lift.peaked) return;
    _letGo = false;
    _lift.spring(0, UiSpring.release, still: false);
  }

  void _pull(Offset to, SpringDescription feel) {
    _across.spring(to.dx, feel, still: false);
    _down.spring(to.dy, feel, still: false);
  }

  @override
  Rect place(Rect rest) => rests
      ? rest
      : GlassPress.place(
          rest,
          lift: _lift.value,
          pull: Offset(_across.value, _down.value),
        );

  void dispose() {
    _lift.dispose();
    _across.dispose();
    _down.dispose();
  }
}

class GlassCarry extends SingleChildRenderObjectWidget {
  const GlassCarry(this.hold, {required super.child, super.key});
  final GlassGive hold;

  @override
  RenderObject createRenderObject(BuildContext context) => _RenderCarry(hold);

  @override
  void updateRenderObject(BuildContext context, RenderObject renderObject) =>
      (renderObject as _RenderCarry).hold = hold;
}

class _RenderCarry extends RenderProxyBox {
  _RenderCarry(this._hold);

  GlassGive _hold;
  set hold(GlassGive value) {
    if (value == _hold) return;
    if (attached) _hold.motion.removeListener(markNeedsPaint);
    _hold = value;
    if (attached) _hold.motion.addListener(markNeedsPaint);
    markNeedsPaint();
  }

  Matrix4 get _carried {
    final rest = Offset.zero & size, now = _hold.place(rest);
    return Matrix4.identity()
      ..translateByDouble(now.center.dx, now.center.dy, 0, 1)
      ..scaleByDouble(now.width / rest.width, now.height / rest.height, 1, 1)
      ..translateByDouble(-rest.center.dx, -rest.center.dy, 0, 1);
  }

  bool get _moves => !_hold.rests && !size.isEmpty;

  @override
  void attach(PipelineOwner owner) {
    super.attach(owner);
    _hold.motion.addListener(markNeedsPaint);
  }

  @override
  void detach() {
    _hold.motion.removeListener(markNeedsPaint);
    super.detach();
  }

  @override
  void paint(PaintingContext context, Offset offset) {
    if (!_moves) {
      layer = null;
      return super.paint(context, offset);
    }
    layer = context.pushTransform(
      needsCompositing,
      offset,
      _carried,
      super.paint,
      oldLayer: layer is TransformLayer ? layer! as TransformLayer : null,
    );
  }

  @override
  bool hitTestChildren(BoxHitTestResult result, {required Offset position}) =>
      _moves
      ? result.addWithPaintTransform(
          transform: _carried,
          position: position,
          hitTest: (result, position) =>
              super.hitTestChildren(result, position: position),
        )
      : super.hitTestChildren(result, position: position);

  @override
  void applyPaintTransform(RenderBox child, Matrix4 transform) {
    if (_moves) transform.multiply(_carried);
  }
}
