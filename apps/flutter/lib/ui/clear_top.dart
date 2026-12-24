import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

import '../domain/settling.dart';
import '../domain/top_veil.dart';
import 'access_scope.dart';
import 'glass_layer.dart';
import 'ground.dart';
import 'ground_sheet.dart';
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

class SystemBlur extends InheritedWidget {
  const SystemBlur(this.drawn, {required super.child, super.key});
  final bool drawn;

  static bool of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<SystemBlur>()?.drawn ?? false;

  static const reach = 16.0;

  static double room(BuildContext context) =>
      of(context) && View.of(context).padding.top > 0 ? reach : 0;

  @override
  bool updateShouldNotify(SystemBlur old) => old.drawn != drawn;
}

class BelowSystemBlur extends StatelessWidget {
  const BelowSystemBlur({required this.child, super.key});
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final screen = MediaQuery.of(context);
    final lower = EdgeInsets.only(top: SystemBlur.room(context));
    return MediaQuery(
      data: screen.copyWith(
        padding: screen.padding + lower,
        viewPadding: screen.viewPadding + lower,
      ),
      child: child,
    );
  }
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

  static bool canBlur = _SoftLayer.source.supported;

  static double status(BuildContext context) {
    final view = View.of(context);
    return view.padding.top / view.devicePixelRatio + SystemBlur.room(context);
  }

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
            shown: TopBarShown.of(context),
            until: widget.clock - SystemBlur.room(context),
            solid: AccessScope.opaque(context),
            paper: Tones.of(context) == Tones.paper,
            still: MediaQuery.maybeDisableAnimationsOf(context) ?? false,
            ground: GroundSheet.of(context),
            status: ClearTop.status(context) - SystemBlur.room(context),
            enabled: widget.enabled && ClearTop.status(context) > 0,
            blurred: !SystemBlur.of(context),
            alone: !ClearTop.canBlur && !SystemBlur.of(context),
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
    required this.solid,
    required this.paper,
    required this.still,
    required this.ground,
    required this.enabled,
    required this.blurred,
    required this.alone,
    required this.status,
    super.child,
  });
  final ValueNotifier<double> above;
  final Animation<double> shown;
  final double until, status;
  final bool solid, paper, still, enabled, blurred, alone;
  final GroundView? ground;

  @override
  _RenderFade createRenderObject(BuildContext context) =>
      _RenderFade(above, this);

  @override
  void updateRenderObject(BuildContext context, _RenderFade renderObject) =>
      renderObject.style = this;
}

class _RenderFade extends RenderProxyBox implements GroundWatcher {
  _RenderFade(this._above, this._style) {
    _calm();
  }
  final ValueNotifier<double> _above;
  static const _nightRest = .083, _dayRest = .945;

  void _calm() {
    _pale = _style.paper;
    _mean = Settling(_rest);
    _light = Settling(_pale ? 1 : 0);
    _looked = null;
    _sampled = null;
  }

  _Fade _style;
  set style(_Fade value) {
    final old = _style;
    if (attached) _listen(false);
    _style = value;
    if (attached) _listen(true);
    if (old.paper != value.paper) _calm();
    if (old.until != value.until ||
        old.solid != value.solid ||
        old.blurred != value.blurred ||
        old.alone != value.alone ||
        old.paper != value.paper) {
      markNeedsPaint();
    }
    _changed();
  }

  late Settling _mean, _light;
  late bool _pale;
  double _strength = 0;
  var _around = EdgeInsets.zero;
  Duration? _looked, _sampled;
  final _soft = LayerHandle<_SoftLayer>();

  double get _rest => _style.paper ? _dayRest : _nightRest;

  void _changed() {
    final next = _style.enabled
        ? TopVeil.arrived(_above.value) * _style.shown.value
        : 0.0;
    if (next == _strength) return;
    if ((next > 0) != (_strength > 0)) markNeedsCompositingBitsUpdate();
    _strength = next;
    markNeedsPaint();
  }

  void _listen(bool on) {
    final act = on ? _above.addListener : _above.removeListener;
    act(_changed);
    final shown = _style.shown;
    on ? shown.addListener(_changed) : shown.removeListener(_changed);
    final soft = _SoftLayer.source;
    on ? soft.addListener(markNeedsPaint) : soft.removeListener(markNeedsPaint);
    on ? _style.ground?.add(this) : _style.ground?.remove(this);
  }

  void _sample(GroundView view, RenderBox sheet) {
    final place = getTransformTo(sheet);
    final box = MatrixUtils.transformRect(place, Offset.zero & size);
    final aside = sheet.size.width - box.right;
    if (box.top <= _style.status + 1 && (box.left - aside).abs() < 1) {
      final around = EdgeInsets.fromLTRB(
        math.max(0, box.left),
        math.max(0, box.top),
        math.max(0, aside),
        0,
      );
      if (around != _around) {
        _around = around;
        markNeedsPaint();
      }
    }
    final area = MatrixUtils.transformRect(place, _bar(TopVeil.bar));
    final page = view.greyUnder(area)?.page ?? _rest;
    if (_style.paper) {
      _pale = _style.alone || TopVeil.paler(pale: _pale, mean: page);
    }
    _mean.aim = page;
    _light.aim = _pale ? 1 : 0;
  }

  Rect _bar(double below) => _around.inflateRect(
    Rect.fromLTRB(0, 0, size.width, _style.until + below),
  );

  @override
  void look(GroundView view, Duration now) {
    final sheet = view.box;
    if (!attached || !hasSize || sheet == null || _style.solid) return;
    if (_strength == 0) return _calm();
    final sampled = _sampled;
    if (sampled == null || now - sampled >= GroundView.every || now < sampled) {
      _sampled = now;
      _sample(view, sheet);
    }
    final before = _looked;
    _looked = now;
    if (_mean.settled && _light.settled) return;
    final since = before == null ? 0 : (now - before).inMicroseconds;
    for (final part in [_mean, _light]) {
      before == null || _style.still
          ? part.arrive()
          : part.step(since.clamp(0, 50000) / 1e6);
    }
    markNeedsPaint();
  }

  @override
  void attach(PipelineOwner owner) {
    super.attach(owner);
    _listen(true);
    _changed();
  }

  @override
  void detach() {
    _listen(false);
    super.detach();
  }

  @override
  void dispose() {
    _soft.layer = null;
    super.dispose();
  }

  @override
  bool get alwaysNeedsCompositing => _strength > 0;

  @override
  void paint(PaintingContext context, Offset offset) {
    if (_strength == 0) {
      layer = null;
      _soft.layer = null;
      return super.paint(context, offset);
    }
    final solid = _style.solid;
    final shared = _style.paper
        ? TopVeil.day(_light.value)
        : TopVeil.night(_mean.value);
    final tone = solid
        ? const TopVeil(hide: 1, dim: 0)
        : _style.alone
        ? shared.withoutBlur
        : shared;
    final until = offset.dy + _style.until;
    final fade = (layer as _FadeLayer?) ?? _FadeLayer();
    layer = fade
      ..cover(
        offset,
        size.width,
        until,
        solid: solid,
        strength: _strength,
        tone: tone,
        veil: Veil(
          until: until,
          tone: tone,
          strength: _strength,
          page: _rest,
          paleness: _light.value,
        ),
      );
    context.pushLayer(fade, super.paint, offset);
    if (solid) {
      _soft.layer = null;
      return;
    }
    if (!_style.blurred) {
      _soft.layer = null;
    } else if (_SoftLayer.source.value case final program?) {
      final soft = _soft.layer ??= _SoftLayer(program);
      soft
        ..area = _bar(TopVeil.softBelow).shift(offset)
        ..until = until
        ..blur = TopVeil.blur * _strength;
      context.addLayer(soft);
    } else {
      _SoftLayer.prepare();
    }
    if (tone.dim > 0) {
      context.canvas.drawRect(
        _bar(TopVeil.below).shift(offset),
        Paint()
          ..shader = _slope(until, (share) => tone.dim * _strength * share),
      );
    }
  }
}

final _stops = [for (final (down, _) in TopVeil.curve) down / TopVeil.below];

ui.Gradient _slope(double until, double Function(double share) alpha) =>
    ui.Gradient.linear(Offset(0, until), Offset(0, until + TopVeil.below), [
      for (final (_, share) in TopVeil.curve)
        Color.fromRGBO(0, 0, 0, alpha(share)),
    ], _stops);

class _FadeLayer extends ShaderMaskLayer {
  _FadeLayer() : super(blendMode: BlendMode.dstIn);
  static const _reach = 600.0, _beside = 80.0;
  Veil? _veil;

  void cover(
    Offset offset,
    double width,
    double until, {
    required bool solid,
    required double strength,
    required TopVeil tone,
    required Veil veil,
  }) {
    _veil = veil;
    maskRect = Rect.fromLTRB(
      offset.dx - _beside,
      until - _reach,
      offset.dx + width + _beside,
      until + TopVeil.below,
    );
    if (solid) {
      final left = Color.fromRGBO(0, 0, 0, 1 - strength);
      shader = ui.Gradient.linear(
        const Offset(0, _reach + TopVeil.bar - 1),
        const Offset(0, _reach + TopVeil.bar),
        [left, const Color(0xff000000)],
      );
      return;
    }
    shader = _slope(_reach, (share) => 1 - strength * tone.hide * share);
  }

  @override
  bool findAnnotations<S extends Object>(
    AnnotationResult<S> result,
    Offset localPosition, {
    required bool onlyFirst,
  }) {
    final veil = _veil;
    if (S == Veil && veil != null) {
      if (localPosition.dy > veil.until + TopVeil.below) return false;
      result.add(
        AnnotationEntry(annotation: veil as S, localPosition: localPosition),
      );
      return true;
    }
    return super.findAnnotations<S>(
      result,
      localPosition,
      onlyFirst: onlyFirst,
    );
  }
}

class _SoftLayer extends BackdropShaderLayer {
  _SoftLayer(super.program);
  static final source = ShaderSource('shaders/veil.frag', strips: true);
  static void prepare() => source.prepare();

  late Rect area;
  double until = 0, blur = 0;

  @override
  Rect? get window => area;

  @override
  List<Object?> get described => [area, until, blur];

  @override
  void write(ui.FragmentShader shader, ScreenPlace screen) {
    shader
      ..setFloat(2, screen.scale)
      ..setFloat(3, screen.at(Offset(area.left, until)).dy)
      ..setFloat(4, blur)
      ..setFloat(5, TopVeil.softBelow);
  }
}
