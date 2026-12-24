import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

class Reach extends SingleChildRenderObjectWidget {
  const Reach({required this.holds, super.child, super.key});
  final bool Function(Offset point) holds;

  @override
  RenderObject createRenderObject(BuildContext context) => RenderReach(holds);

  @override
  void updateRenderObject(BuildContext context, RenderReach renderObject) =>
      renderObject.holds = holds;
}

class RenderReach extends RenderProxyBox {
  RenderReach(this.holds);
  bool Function(Offset point) holds;

  @override
  bool hitTest(BoxHitTestResult result, {required Offset position}) =>
      holds(position) && super.hitTest(result, position: position);
}
