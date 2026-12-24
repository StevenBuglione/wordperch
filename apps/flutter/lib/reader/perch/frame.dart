import 'dart:math' as math;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

class PerchFrame extends MultiChildRenderObjectWidget {
  PerchFrame({
    required Widget art,
    required Widget form,
    required Widget foot,
    required this.view,
    required this.safe,
    required this.keyboard,
    super.key,
  }) : super(children: [art, form, foot]);

  final Size view;
  final EdgeInsets safe;
  final double keyboard;

  @override
  RenderPerchFrame createRenderObject(BuildContext context) =>
      RenderPerchFrame(view, safe, keyboard);

  @override
  void updateRenderObject(
    BuildContext context,
    RenderPerchFrame renderObject,
  ) => renderObject
    ..view = view
    ..safe = safe
    ..keyboard = keyboard;
}

class _Place extends ContainerBoxParentData<RenderBox> {}

class RenderPerchFrame extends RenderBox
    with
        ContainerRenderObjectMixin<RenderBox, _Place>,
        RenderBoxContainerDefaultsMixin<RenderBox, _Place> {
  RenderPerchFrame(this._view, this._safe, this._keyboard);

  static const margin = 20.0, widest = 410.0;
  static const artShare = 414 / 852, footRoom = 30.0;

  Size _view;
  set view(Size value) {
    if (_view == value) return;
    _view = value;
    markNeedsLayout();
  }

  EdgeInsets _safe;
  set safe(EdgeInsets value) {
    if (_safe == value) return;
    _safe = value;
    markNeedsLayout();
  }

  double _keyboard;
  set keyboard(double value) {
    if (_keyboard == value) return;
    _keyboard = value;
    markNeedsLayout();
  }

  @override
  void setupParentData(RenderBox child) {
    if (child.parentData is! _Place) child.parentData = _Place();
  }

  @override
  void performLayout() {
    final art = firstChild!, form = childAfter(art)!, foot = lastChild!;
    final seen = _view.height - _keyboard;
    final wide = _view.width > _view.height;
    final across = wide ? _view.width * .46 : 0.0;
    final room =
        _view.width -
        across -
        margin * 2 -
        (wide ? _safe.right : _safe.horizontal);
    final width = math.min(widest, room);
    final left = wide
        ? across + margin + (room - width) / 2
        : (_view.width - width) / 2;
    void put(RenderBox child, double x, double y) =>
        (child.parentData! as _Place).offset = Offset(x, y);

    form.layout(BoxConstraints.tightFor(width: width), parentUsesSize: true);
    foot.layout(BoxConstraints.tightFor(width: width), parentUsesSize: true);
    final below = foot.size.height + math.max(footRoom, _safe.bottom);
    final double top, bottom;
    if (wide) {
      final full = form.size.height + below;
      top = math.max(_safe.top + 16, (seen - full) / 2);
      bottom = math.max(seen, top + full);
      art.layout(BoxConstraints.tight(Size(across + _safe.left, seen * .88)));
      put(art, 0, 0);
    } else {
      final typing = _keyboard > 0;
      final need = form.size.height + (typing ? 12 : below);
      final least = _safe.top + 110;
      top = math.max(least, math.min(_view.height * artShare, seen - need));
      bottom = math.max(seen, top + form.size.height + below);
      art.layout(BoxConstraints.tight(Size(_view.width, top)));
      put(art, 0, 0);
    }
    put(form, left, top);
    put(foot, left, bottom - below);
    size = constraints.constrain(Size(_view.width, bottom));
  }

  @override
  double computeMinIntrinsicHeight(double width) => _view.height;

  @override
  double computeMaxIntrinsicHeight(double width) => _view.height;

  @override
  bool hitTestChildren(BoxHitTestResult result, {required Offset position}) =>
      defaultHitTestChildren(result, position: position);

  @override
  void paint(PaintingContext context, Offset offset) =>
      defaultPaint(context, offset);
}

class PerchSwap extends MultiChildRenderObjectWidget {
  PerchSwap({
    required this.progress,
    required Widget arriving,
    Widget? leaving,
    super.key,
  }) : super(children: [arriving, ?leaving]);
  final double progress;

  @override
  RenderPerchSwap createRenderObject(BuildContext context) =>
      RenderPerchSwap(progress);

  @override
  void updateRenderObject(BuildContext context, RenderPerchSwap renderObject) =>
      renderObject.progress = progress;
}

class RenderPerchSwap extends RenderBox
    with
        ContainerRenderObjectMixin<RenderBox, _Place>,
        RenderBoxContainerDefaultsMixin<RenderBox, _Place> {
  RenderPerchSwap(this._progress);

  double _progress;
  set progress(double value) {
    if (_progress == value) return;
    _progress = value;
    markNeedsLayout();
  }

  @override
  void setupParentData(RenderBox child) {
    if (child.parentData is! _Place) child.parentData = _Place();
  }

  @override
  void performLayout() {
    final sides = BoxConstraints.tightFor(width: constraints.maxWidth);
    final arriving = firstChild!..layout(sides, parentUsesSize: true);
    var tall = arriving.size.height;
    if (childAfter(arriving) case final leaving?) {
      leaving.layout(sides, parentUsesSize: true);
      tall =
          leaving.size.height +
          (tall - leaving.size.height) * _progress.clamp(0, 1);
    }
    size = constraints.constrain(Size(constraints.maxWidth, tall));
  }

  @override
  bool hitTestChildren(BoxHitTestResult result, {required Offset position}) =>
      firstChild!.hitTest(result, position: position);

  @override
  void paint(PaintingContext context, Offset offset) =>
      defaultPaint(context, offset);
}
