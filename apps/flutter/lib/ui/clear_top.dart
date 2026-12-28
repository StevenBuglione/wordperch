import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

import '../domain/glass_tone.dart';
import '../domain/top_veil.dart';
import 'access_scope.dart';
import 'full_sheet.dart';
import 'glass_layer.dart';
import 'ground.dart';
import 'ground_sheet.dart';
import 'standing_title.dart';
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

class OnSharedLight extends InheritedWidget {
  const OnSharedLight({required super.child, super.key});

  static bool of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<OnSharedLight>() != null;

  @override
  bool updateShouldNotify(OnSharedLight old) => false;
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

  static EdgeInsets sides(BuildContext context) {
    final view = View.of(context);
    final taken = EdgeInsets.fromViewPadding(
      view.viewPadding,
      view.devicePixelRatio,
    );
    return EdgeInsets.only(left: taken.left, right: taken.right);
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

  Color _page(BuildContext context) =>
      switch (context.findAncestorWidgetOfExactType<Grounded>()?.ground) {
        PlainGround(:final color?) => color,
        _ => Tones.of(context).canvas,
      };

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
            tones: Tones.of(context),
            page: _page(context),
            ground: GroundSheet.of(context),
            status: ClearTop.status(context) - SystemBlur.room(context),
            sides: ClearTop.sides(context),
            starts: FullSheet.holds(context),
            titles: TitleStand.of(context),
            clocked: ClearTop.status(context) > 0,
            enabled: widget.enabled,
            blurred: !SystemBlur.of(context),
            alone: !ClearTop.canBlur && !SystemBlur.of(context),
            dissolves: OnSharedLight.of(context),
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
    required this.tones,
    required this.page,
    required this.ground,
    required this.starts,
    required this.titles,
    required this.clocked,
    required this.enabled,
    required this.blurred,
    required this.alone,
    required this.dissolves,
    required this.status,
    required this.sides,
    super.child,
  });
  final ValueNotifier<double> above;
  final Animation<double> shown;
  final double until, status;
  final EdgeInsets sides;
  final bool solid, starts, clocked, enabled, blurred, alone, dissolves;
  final StandingTitles? titles;
  final Tones tones;
  final Color page;
  final GroundView? ground;

  @override
  _RenderFade createRenderObject(BuildContext context) =>
      _RenderFade(above, this);

  @override
  void updateRenderObject(BuildContext context, _RenderFade renderObject) =>
      renderObject.style = this;
}

abstract interface class TopFade {
  double get scrolled;
  double coverAt(double down);
}

class _RenderFade extends RenderProxyBox implements GroundWatcher, TopFade {
  _RenderFade(this._above, this._style);
  final ValueNotifier<double> _above;

  _Fade _style;
  set style(_Fade value) {
    final old = _style;
    if (attached) _listen(false);
    _style = value;
    if (attached) _listen(true);
    if (old.until != value.until ||
        old.solid != value.solid ||
        old.blurred != value.blurred ||
        old.alone != value.alone ||
        old.dissolves != value.dissolves ||
        old.page != value.page ||
        old.tones != value.tones) {
      markNeedsPaint();
    }
    value.titles?.ask();
    _changed();
  }

  double _strength = 0;
  var _around = EdgeInsets.zero;
  Duration? _sampled;
  final _soft = LayerHandle<_SoftLayer>();

  Color get _page => _style.page;

  double _held = TopVeil.holds, _titled = 0;

  void _measure() {
    final clock = _style.until;
    final (:foot, :shown) = attached && hasSize
        ? _style.titles!.over(this, within: clock + TopVeil.below)
        : (foot: null, shown: 0.0);
    _titled = shown;
    final held = foot == null
        ? TopVeil.holds
        : TopVeil.held(foot - clock, shown: shown);
    if ((held - _held).abs() >= .5) {
      _held = held;
      markNeedsPaint();
    }
    _changed();
  }

  void _changed() {
    final next = _style.enabled
        ? TopVeil.arrived(_above.value) *
              _style.shown.value *
              (_style.clocked ? 1 : _titled)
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
    final titles = _style.titles;
    on ? titles?.addListener(_measure) : titles?.removeListener(_measure);
    final soft = _SoftLayer.source;
    on ? soft.addListener(markNeedsPaint) : soft.removeListener(markNeedsPaint);
    on ? _style.ground?.add(this) : _style.ground?.remove(this);
  }

  @override
  double get scrolled => _above.value;

  @override
  double coverAt(double down) => _style.solid
      ? (down <= _style.until + TopVeil.bar ? _strength : 0)
      : _strength * TopVeil.share(down - _style.until, held: _held);

  Rect _bar(double below) => _around.inflateRect(
    Rect.fromLTRB(0, 0, size.width, _style.until + below),
  );

  @override
  void look(GroundView view, Duration now) {
    final sheet = view.box;
    if (!attached || !hasSize || sheet == null || _strength == 0) return;
    if (!GroundView.due(_sampled, now)) return;
    _sampled = now;
    final place = getTransformTo(sheet);
    final box = MatrixUtils.transformRect(place, Offset.zero & size);
    final aside = sheet.size.width - box.right;
    var around = _around;
    if (!_style.starts &&
        box.top <= _style.status + 1 &&
        ((box.left - aside).abs() < 1 ||
            (box.left - _style.sides.left).abs() < 1 &&
                (aside - _style.sides.right).abs() < 1)) {
      around = EdgeInsets.fromLTRB(
        math.max(0, box.left),
        math.max(0, box.top),
        math.max(0, aside),
        0,
      );
    }
    if (around == _around) return;
    _around = around;
    markNeedsPaint();
  }

  @override
  void attach(PipelineOwner owner) {
    super.attach(owner);
    _listen(true);
    _changed();
  }

  @override
  void performLayout() {
    super.performLayout();
    _style.titles?.ask();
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
    if (_style.dissolves) return _dissolve(context, offset);
    final paper = _style.tones == Tones.paper;
    final tone = paper ? TopVeil.day : TopVeil.night;
    final until = offset.dy + _style.until;
    final held = layer;
    final veiled = held is _VeiledLayer ? held : _VeiledLayer();
    layer = veiled
      ..veil = Veil(
        until: until,
        held: _held,
        tone: tone,
        strength: _strength,
        page: greyOf(_page.r, _page.g, _page.b),
        paleness: paper ? 1 : 0,
      );
    context.pushLayer(veiled, super.paint, offset);
    if (_style.solid) {
      _soft.layer = null;
      return _cover(context, offset, 1, edge: true);
    }
    final program = _SoftLayer.source.value;
    if (_style.blurred && !_style.alone && program != null) {
      final soft = _soft.layer ??= _SoftLayer(program);
      soft
        ..area = _bar(TopVeil.window).shift(offset)
        ..until = until
        ..held = _held
        ..within = _style.starts ? TopVeil.nearBlur * 2 : 0
        ..tone = tone
        ..page = _page
        ..strength = _strength;
      return context.addLayer(soft);
    }
    _soft.layer = null;
    if (_style.blurred && !_style.alone) _SoftLayer.prepare();
    _cover(context, offset, _style.alone ? TopVeil.alone : 1 - tone.left);
  }

  void _dissolve(PaintingContext context, Offset offset) {
    _soft.layer = null;
    final held = layer;
    final mask = held is ShaderMaskLayer ? held : ShaderMaskLayer();
    final top = Rect.fromLTRB(0, 0, size.width, _style.until + TopVeil.below);
    layer = mask
      ..shader = _fall(
        _style.until,
        (share) =>
            Color.from(alpha: 1 - _strength * share, red: 1, green: 1, blue: 1),
      )
      ..maskRect = top.shift(offset)
      ..blendMode = BlendMode.dstIn;
    context.pushLayer(mask, super.paint, offset);
  }

  ui.Shader _fall(double until, Color Function(double share) shown) =>
      ui.Gradient.linear(
        Offset(0, until + _held),
        Offset(0, until + TopVeil.below),
        [
          for (var i = 0; i <= _steps; i++)
            shown(
              TopVeil.share(
                _held + (TopVeil.below - _held) * i / _steps,
                held: _held,
              ),
            ),
        ],
        [for (var i = 0; i <= _steps; i++) i / _steps],
      );

  void _cover(
    PaintingContext context,
    Offset offset,
    double hidden, {
    bool edge = false,
  }) {
    final area = _bar(edge ? TopVeil.bar : TopVeil.below).shift(offset);
    final until = offset.dy + _style.until, most = hidden * _strength;
    context.canvas.drawRect(
      area,
      edge
          ? (Paint()..color = _page.withValues(alpha: most))
          : (Paint()
              ..shader = _fall(
                until,
                (share) => _page.withValues(alpha: most * share),
              )),
    );
  }

  static const _steps = 20;
}

class _VeiledLayer extends ContainerLayer {
  Veil? veil;

  @override
  bool findAnnotations<S extends Object>(
    AnnotationResult<S> result,
    Offset localPosition, {
    required bool onlyFirst,
  }) {
    final veil = this.veil;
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
  late TopVeil tone;
  late Color page;
  double until = 0, held = TopVeil.holds, strength = 0, within = 0;

  @override
  Rect? get window => area;

  @override
  double get softens => TopVeil.nearBlur;

  @override
  List<Object?> get described => [
    area,
    until,
    held,
    within,
    tone,
    page,
    strength,
  ];

  @override
  void write(ui.FragmentShader shader, ScreenPlace screen) {
    final from = screen.at(area.topLeft + Offset(within, within));
    final to = screen.at(area.bottomRight - Offset(within, 0));
    final values = [
      screen.scale,
      screen.at(Offset(area.left, until)).dy,
      held,
      TopVeil.below - held,
      page.r,
      page.g,
      page.b,
      strength,
      tone.near,
      tone.wide,
      tone.rich,
      TopVeil.wideBlur,
      from.dx,
      from.dy,
      to.dx,
      to.dy,
      TopVeil.blurHolds,
      TopVeil.blurFall,
      TopVeil.ends,
    ];
    for (final (i, value) in values.indexed) {
      shader.setFloat(i + 2, value);
    }
  }
}
