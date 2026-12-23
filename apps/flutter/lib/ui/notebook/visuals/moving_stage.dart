import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

typedef Pose = ({Offset at, double scale, double turn, double alpha});

abstract class StagePlan extends ChangeNotifier {
  BoxConstraints room(int child, double width);
  void arrange(double width, List<Size> sizes);
  double get height;
  Pose? pose(int child);
  bool present(int child);
  bool get moving;
  void prepare(Canvas canvas) {}
  void under(Canvas canvas, Offset Function(Offset) toLocal) {}
  void over(Canvas canvas, Offset Function(Offset) toLocal) {}
}

class MovingStage extends MultiChildRenderObjectWidget {
  const MovingStage({required this.plan, super.key, super.children});
  final StagePlan plan;

  @override
  RenderMovingStage createRenderObject(BuildContext context) =>
      RenderMovingStage(plan);

  @override
  void updateRenderObject(
    BuildContext context,
    RenderMovingStage renderObject,
  ) => renderObject.plan = plan;
}

class _Place extends ContainerBoxParentData<RenderBox> {}

class RenderMovingStage extends RenderBox
    with
        ContainerRenderObjectMixin<RenderBox, _Place>,
        RenderBoxContainerDefaultsMixin<RenderBox, _Place> {
  RenderMovingStage(this._plan);
  StagePlan _plan;
  double? _tall;
  bool _wasMoving = false, _ready = false;

  set plan(StagePlan next) {
    if (identical(_plan, next)) return;
    if (attached) _plan.removeListener(_changed);
    _plan = next;
    if (attached) _plan.addListener(_changed);
    markNeedsLayout();
  }

  void _changed() {
    if (_wasMoving != _plan.moving) {
      _wasMoving = _plan.moving;
      markNeedsSemanticsUpdate();
    }
    if (_tall == null || (_plan.height - _tall!).abs() > .01) {
      markNeedsLayout();
    } else {
      markNeedsPaint();
    }
  }

  @override
  void attach(PipelineOwner owner) {
    super.attach(owner);
    _plan.addListener(_changed);
  }

  @override
  void detach() {
    _plan.removeListener(_changed);
    super.detach();
  }

  @override
  void setupParentData(RenderBox child) {
    if (child.parentData is! _Place) child.parentData = _Place();
  }

  @override
  void performLayout() {
    final width = constraints.maxWidth;
    final sizes = <Size>[];
    var i = 0;
    for (var child = firstChild; child != null; child = childAfter(child)) {
      child.layout(_plan.room(i++, width), parentUsesSize: true);
      sizes.add(child.size);
    }
    _plan.arrange(width, sizes);
    _tall = _plan.height;
    size = constraints.constrain(Size(width, _tall!));
  }

  @override
  double computeMinIntrinsicWidth(double height) => 0;
  @override
  double computeMaxIntrinsicWidth(double height) => 0;

  Matrix4 _matrix(Pose pose, Size size) {
    if (pose.scale == 1 && pose.turn == 0) {
      return Matrix4.translationValues(pose.at.dx, pose.at.dy, 0);
    }
    final middle = size.center(Offset.zero);
    return Matrix4.translationValues(
        pose.at.dx + middle.dx,
        pose.at.dy + middle.dy,
        0,
      )
      ..rotateZ(pose.turn)
      ..scaleByDouble(pose.scale, pose.scale, 1, 1)
      ..translateByDouble(-middle.dx, -middle.dy, 0, 1);
  }

  @override
  void paint(PaintingContext context, Offset offset) {
    void drawn(void Function(Canvas, Offset Function(Offset)) draw) {
      context.canvas
        ..save()
        ..translate(offset.dx, offset.dy);
      draw(context.canvas, globalToLocal);
      context.canvas.restore();
    }

    final first = !_ready;
    _ready = true;
    if (first) drawn((canvas, _) => _plan.prepare(canvas));
    drawn(_plan.under);
    var i = 0;
    for (var child = firstChild; child != null; child = childAfter(child)) {
      final pose = _plan.pose(i++);
      if (pose == null || pose.alpha <= .004) continue;
      final box = child;
      void placed(PaintingContext context, Offset offset) {
        if (pose.scale == 1 && pose.turn == 0) {
          context.paintChild(box, offset + pose.at);
        } else {
          context.pushTransform(
            needsCompositing,
            offset,
            _matrix(pose, box.size),
            (context, offset) => context.paintChild(box, offset),
          );
        }
      }

      if (pose.alpha >= .996 && !first) {
        placed(context, offset);
      } else {
        context.pushOpacity(
          offset,
          first ? 254 : (pose.alpha * 255).round(),
          placed,
        );
      }
    }
    drawn(_plan.over);
  }

  @override
  bool get alwaysNeedsCompositing => true;

  int _indexOf(RenderObject wanted) {
    var i = 0;
    for (var child = firstChild; child != null; child = childAfter(child)) {
      if (child == wanted) return i;
      i++;
    }
    return -1;
  }

  @override
  void applyPaintTransform(RenderBox child, Matrix4 transform) {
    final pose = _plan.pose(_indexOf(child));
    if (pose != null) transform.multiply(_matrix(pose, child.size));
  }

  @override
  bool hitTestChildren(BoxHitTestResult result, {required Offset position}) {
    if (_plan.moving) return false;
    var i = childCount - 1;
    for (var child = lastChild; child != null; child = childBefore(child)) {
      final index = i--;
      final pose = _plan.pose(index);
      if (pose == null || pose.alpha < .5 || !_plan.present(index)) continue;
      final box = child;
      final hit = result.addWithPaintTransform(
        transform: _matrix(pose, box.size),
        position: position,
        hitTest: (result, at) => box.hitTest(result, position: at),
      );
      if (hit) return true;
    }
    return false;
  }

  @override
  void visitChildrenForSemantics(RenderObjectVisitor visitor) {
    var i = 0;
    for (var child = firstChild; child != null; child = childAfter(child)) {
      if (_plan.present(i++)) visitor(child);
    }
  }
}
