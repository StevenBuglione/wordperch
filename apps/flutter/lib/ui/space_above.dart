import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

class SpaceAbove extends SingleChildRenderObjectWidget {
  const SpaceAbove(this.space, Widget child, {super.key}) : super(child: child);
  final double space;

  @override
  RenderSpaceAbove createRenderObject(BuildContext context) =>
      RenderSpaceAbove(space);

  @override
  void updateRenderObject(
    BuildContext context,
    RenderSpaceAbove renderObject,
  ) => renderObject.space = space;
}

class RenderSpaceAbove extends RenderShiftedBox {
  RenderSpaceAbove(this._space) : super(null);
  double _space;

  set space(double value) {
    if (value == _space) return;
    _space = value;
    markNeedsLayout();
  }

  double _over(double height) => height > 0 ? height + _space : height;

  BoxConstraints _under(BoxConstraints given) =>
      given.deflate(EdgeInsets.only(top: _space));

  Size _around(BoxConstraints given, Size content) =>
      given.constrain(Size(content.width, _over(content.height)));

  @override
  double computeMinIntrinsicHeight(double width) =>
      _over(super.computeMinIntrinsicHeight(width));

  @override
  double computeMaxIntrinsicHeight(double width) =>
      _over(super.computeMaxIntrinsicHeight(width));

  @override
  Size computeDryLayout(BoxConstraints constraints) => _around(
    constraints,
    child?.getDryLayout(_under(constraints)) ?? Size.zero,
  );

  @override
  void performLayout() {
    final content = child;
    if (content == null) {
      size = constraints.smallest;
      return;
    }
    content.layout(_under(constraints), parentUsesSize: true);
    size = _around(constraints, content.size);
    (content.parentData! as BoxParentData).offset = Offset(
      0,
      content.size.height > 0 ? _space : 0,
    );
  }
}
