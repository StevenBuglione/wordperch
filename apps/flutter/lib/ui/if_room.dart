import 'package:flutter/rendering.dart';
import 'package:material_ui/material_ui.dart';

class IfRoom extends SingleChildRenderObjectWidget {
  const IfRoom({required this.fits, required super.child, super.key});
  final ValueChanged<bool> fits;

  @override
  RenderObject createRenderObject(BuildContext context) => _RenderIfRoom(fits);

  @override
  void updateRenderObject(BuildContext context, RenderObject renderObject) =>
      (renderObject as _RenderIfRoom).fits = fits;
}

class _RenderIfRoom extends RenderProxyBox {
  _RenderIfRoom(this.fits);
  ValueChanged<bool> fits;
  bool? _told;
  bool _shown = false;

  @override
  void performLayout() {
    final child = this.child;
    if (child == null) {
      size = constraints.smallest;
      return;
    }
    child.layout(
      constraints.copyWith(minHeight: 0, maxHeight: double.infinity),
      parentUsesSize: true,
    );
    _shown = child.size.height <= constraints.maxHeight;
    size = constraints.constrain(
      Size(child.size.width, _shown ? child.size.height : 0),
    );
    if (_told == _shown) return;
    final now = _told = _shown;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (attached) fits(now);
    });
  }

  @override
  void paint(PaintingContext context, Offset offset) {
    if (_shown) super.paint(context, offset);
  }

  @override
  bool hitTestChildren(BoxHitTestResult result, {required Offset position}) =>
      _shown && super.hitTestChildren(result, position: position);

  @override
  void visitChildrenForSemantics(RenderObjectVisitor visitor) {
    if (_shown) super.visitChildrenForSemantics(visitor);
  }
}
