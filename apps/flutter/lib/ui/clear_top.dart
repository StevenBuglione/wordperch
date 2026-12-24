import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

import 'ground.dart';

enum TopFade { none, clock }

class ClearTop extends StatefulWidget {
  const ClearTop({
    required this.clock,
    required this.child,
    this.enabled = true,
    super.key,
  });
  final double clock;
  final bool enabled;
  final Widget child;

  static const fade = TopFade.none;

  static double status(BuildContext context) {
    final view = View.of(context);
    return view.padding.top / view.devicePixelRatio;
  }

  static double depth(BuildContext context) =>
      math.min(14, status(context) * .25);

  static const ramp = 16.0;

  @override
  State<ClearTop> createState() => _ClearTopState();
}

class _ClearTopState extends State<ClearTop> {
  final _above = ValueNotifier<double>(0);

  bool _follow(ScrollMetrics metrics, int depth) {
    if (depth == 0 && metrics.axis == Axis.vertical) {
      _above.value = hiddenAbove(metrics);
    }
    return false;
  }

  @override
  void dispose() {
    _above.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) =>
      NotificationListener<ScrollMetricsNotification>(
        onNotification: (note) => _follow(note.metrics, note.depth),
        child: NotificationListener<ScrollUpdateNotification>(
          onNotification: (note) => _follow(note.metrics, note.depth),
          child: _Fade(
            above: _above,
            until: widget.clock,
            depth: ClearTop.depth(context),
            enabled: widget.enabled && ClearTop.fade == TopFade.clock,
            child: widget.child,
          ),
        ),
      );
}

double hiddenAbove(ScrollMetrics metrics) =>
    axisDirectionIsReversed(metrics.axisDirection)
    ? metrics.extentAfter
    : metrics.pixels - metrics.minScrollExtent;

class _Fade extends SingleChildRenderObjectWidget {
  const _Fade({
    required this.above,
    required this.until,
    required this.depth,
    required this.enabled,
    super.child,
  });
  final ValueNotifier<double> above;
  final double until, depth;
  final bool enabled;

  @override
  _RenderFade createRenderObject(BuildContext context) =>
      _RenderFade(above, until, depth, enabled);

  @override
  void updateRenderObject(BuildContext context, _RenderFade renderObject) =>
      renderObject
        ..until = until
        ..depth = depth
        ..enabled = enabled;
}

class _RenderFade extends RenderProxyBox {
  _RenderFade(this._above, this._until, this._depth, this._enabled);
  final ValueNotifier<double> _above;

  double _until;
  set until(double value) {
    if (value == _until) return;
    _until = value;
    markNeedsPaint();
  }

  double _depth;
  set depth(double value) {
    if (value == _depth) return;
    _depth = value;
    _changed();
    markNeedsPaint();
  }

  bool _enabled;
  set enabled(bool value) {
    if (value == _enabled) return;
    _enabled = value;
    _changed();
  }

  double _strength = 0;

  void _changed() {
    final next = _enabled && _depth > 0
        ? (_above.value / ClearTop.ramp).clamp(0.0, 1.0)
        : 0.0;
    if (next == _strength) return;
    if ((next > 0) != (_strength > 0)) markNeedsCompositingBitsUpdate();
    _strength = next;
    markNeedsPaint();
  }

  @override
  void attach(PipelineOwner owner) {
    super.attach(owner);
    _above.addListener(_changed);
    _changed();
  }

  @override
  void detach() {
    _above.removeListener(_changed);
    super.detach();
  }

  @override
  bool get alwaysNeedsCompositing => _strength > 0;

  @override
  void paint(PaintingContext context, Offset offset) {
    if (_strength == 0) {
      layer = null;
      return super.paint(context, offset);
    }
    final fade = (layer as _FadeLayer?) ?? _FadeLayer();
    layer = fade
      ..cover(offset, size.width, offset.dy + _until, _depth, _strength);
    context.pushLayer(fade, super.paint, offset);
  }
}

class _FadeLayer extends ShaderMaskLayer {
  _FadeLayer() : super(blendMode: BlendMode.dstIn);
  static const _reach = 600.0, _beside = 80.0;
  var _dark = 0.0;

  void cover(
    Offset offset,
    double width,
    double until,
    double depth,
    double strength,
  ) {
    final area = Rect.fromLTRB(
      offset.dx - _beside,
      until - _reach,
      offset.dx + width + _beside,
      until,
    );
    _dark = until - depth * .5;
    maskRect = area;
    shader = ui.Gradient.linear(
      Offset(0, _reach - depth),
      const Offset(0, _reach),
      [
        for (final share in const [0.0, .1, .5, .9, 1.0])
          Color.fromRGBO(0, 0, 0, 1 - strength * (1 - share)),
      ],
      const [0, .2, .5, .8, 1],
    );
  }

  @override
  bool findAnnotations<S extends Object>(
    AnnotationResult<S> result,
    Offset localPosition, {
    required bool onlyFirst,
  }) {
    if (S == Ground && localPosition.dy < _dark) return false;
    return super.findAnnotations<S>(
      result,
      localPosition,
      onlyFirst: onlyFirst,
    );
  }
}
