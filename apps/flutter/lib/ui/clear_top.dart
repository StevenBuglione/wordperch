import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

import 'access_scope.dart';
import 'ground.dart';
import 'tones.dart';

class TopBarShown extends InheritedWidget {
  const TopBarShown(this.amount, {required super.child, super.key});
  final Animation<double> amount;

  static Animation<double> of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<TopBarShown>()?.amount ??
      kAlwaysCompleteAnimation;

  @override
  bool updateShouldNotify(TopBarShown old) => old.amount != amount;
}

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

  static double status(BuildContext context) {
    final view = View.of(context);
    return view.padding.top / view.devicePixelRatio;
  }

  static const below = 88.0, arrival = 40.0, most = .94;
  static const curve = <(double, double)>[
    (0, 1),
    (4, .985),
    (10, .96),
    (16, .935),
    (22, .885),
    (28, .805),
    (34, .71),
    (40, .587),
    (46, .456),
    (52, .33),
    (58, .218),
    (64, .124),
    (70, .06),
    (76, .025),
    (82, .008),
    (88, 0),
  ];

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
  Widget build(
    BuildContext context,
  ) => NotificationListener<ScrollMetricsNotification>(
    onNotification: (note) => _follow(note.metrics, note.depth),
    child: NotificationListener<ScrollUpdateNotification>(
      onNotification: (note) => _follow(note.metrics, note.depth),
      child: _Fade(
        above: _above,
        shown: TopBarShown.of(context),
        until: widget.clock,
        most: AccessScope.opaque(context) || Tones.of(context) == Tones.contrast
            ? 1
            : ClearTop.most,
        enabled: widget.enabled && ClearTop.status(context) > 0,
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
    required this.shown,
    required this.until,
    required this.most,
    required this.enabled,
    super.child,
  });
  final ValueNotifier<double> above;
  final Animation<double> shown;
  final double until, most;
  final bool enabled;

  @override
  _RenderFade createRenderObject(BuildContext context) =>
      _RenderFade(above, shown, until, most, enabled);

  @override
  void updateRenderObject(BuildContext context, _RenderFade renderObject) =>
      renderObject
        ..shown = shown
        ..until = until
        ..most = most
        ..enabled = enabled;
}

class _RenderFade extends RenderProxyBox {
  _RenderFade(this._above, this._shown, this._until, this._most, this._enabled);
  final ValueNotifier<double> _above;

  Animation<double> _shown;
  set shown(Animation<double> value) {
    if (value == _shown) return;
    if (attached) _shown.removeListener(_changed);
    _shown = value;
    if (attached) _shown.addListener(_changed);
    _changed();
  }

  double _until;
  set until(double value) {
    if (value == _until) return;
    _until = value;
    markNeedsPaint();
  }

  double _most;
  set most(double value) {
    if (value == _most) return;
    _most = value;
    _changed();
  }

  bool _enabled;
  set enabled(bool value) {
    if (value == _enabled) return;
    _enabled = value;
    _changed();
  }

  double _strength = 0;

  void _changed() {
    final arrived = (_above.value / ClearTop.arrival).clamp(0.0, 1.0);
    final next = _enabled
        ? arrived * arrived * (3 - 2 * arrived) * _shown.value * _most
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
    _shown.addListener(_changed);
    _changed();
  }

  @override
  void detach() {
    _above.removeListener(_changed);
    _shown.removeListener(_changed);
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
    layer = fade..cover(offset, size.width, offset.dy + _until, _strength);
    context.pushLayer(fade, super.paint, offset);
  }
}

class _FadeLayer extends ShaderMaskLayer {
  _FadeLayer() : super(blendMode: BlendMode.dstIn);
  static const _reach = 600.0, _beside = 80.0;
  static final _stops = [
    for (final (down, _) in ClearTop.curve) down / ClearTop.below,
  ];
  var _hidden = double.negativeInfinity;

  void cover(Offset offset, double width, double until, double strength) {
    maskRect = Rect.fromLTRB(
      offset.dx - _beside,
      until - _reach,
      offset.dx + width + _beside,
      until + ClearTop.below,
    );
    _hidden = strength > .5 ? until : double.negativeInfinity;
    shader = ui.Gradient.linear(
      const Offset(0, _reach),
      const Offset(0, _reach + ClearTop.below),
      [
        for (final (_, share) in ClearTop.curve)
          Color.fromRGBO(0, 0, 0, 1 - strength * share),
      ],
      _stops,
    );
  }

  @override
  bool findAnnotations<S extends Object>(
    AnnotationResult<S> result,
    Offset localPosition, {
    required bool onlyFirst,
  }) {
    if (S == Ground && localPosition.dy < _hidden) return false;
    return super.findAnnotations<S>(
      result,
      localPosition,
      onlyFirst: onlyFirst,
    );
  }
}
