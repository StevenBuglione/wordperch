import 'package:flutter/gestures.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

import 'ground_sheet.dart';
import 'shades.dart';

class PageEdge extends StatefulWidget {
  const PageEdge({
    required this.canvas,
    required this.wear,
    required this.child,
    this.shades,
    super.key,
  });
  final Color canvas;
  final ValueChanged<Color> wear;
  final Shades? shades;
  final Widget child;

  @override
  State<PageEdge> createState() => _PageEdgeState();
}

class _PageEdgeState extends State<PageEdge> implements GroundWatcher {
  GroundView? _view;
  Color? _worn, _canvas, _ground;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _view?.remove(this);
    _view = GroundSheet.of(context)?..add(this);
  }

  @override
  void dispose() {
    _view?.remove(this);
    super.dispose();
  }

  @override
  void look(GroundView view, Duration now) {
    final page = view.box;
    if (page == null) return;
    final clockHasItsOwnBar = MediaQuery.paddingOf(context).top == 0;
    final edge = clockHasItsOwnBar
        ? page.size.topCenter(const Offset(0, 1))
        : page.size.bottomCenter(const Offset(0, -1));
    if (widget.canvas != _canvas) _ground = null;
    _canvas = widget.canvas;
    final hit = BoxHitTestResult();
    page.hitTest(hit, position: edge);
    final touched = {for (final entry in hit.path) entry.target};
    final surface = _surfaceIn(touched, page.size.width);
    final sheetIsHere =
        surface != null && (widget.shades?.holds(touched) ?? false);
    if (!sheetIsHere) _ground = view.colorAt(edge) ?? surface ?? _ground;
    final behind = _ground ?? widget.canvas;
    final next = sheetIsHere ? surface : widget.shades?.over(behind) ?? behind;
    if (next == _worn) return;
    _worn = next;
    widget.wear(next);
  }

  Color? _surfaceIn(Set<HitTestTarget> touched, double across) {
    for (final target in touched) {
      final (color, width) = switch (target) {
        final RenderPhysicalModel model => (model.color, model.size.width),
        final RenderPhysicalShape shape => (shape.color, shape.size.width),
        _ => (null, 0.0),
      };
      if (color != null && color.a == 1 && width >= across) return color;
    }
    return null;
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
