import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

import '../domain/glass_tone.dart';
import 'glass_layer.dart';
import 'glass_look.dart';
import 'glass_mood.dart';
import 'ground_sheet.dart';

export 'glass_layer.dart' show GlassShape, GlassTouch;

class GlassPane extends SingleChildRenderObjectWidget {
  const GlassPane({
    required this.shapes,
    this.look,
    this.motion,
    this.melt,
    this.presence,
    this.touch,
    this.inks = const [],
    this.apart = false,
    super.child,
    super.key,
  });

  final List<GlassShape> Function(Size size) shapes;
  final GlassLook? look;
  final double Function()? melt, presence;
  final Listenable? motion;
  final ValueNotifier<GlassTouch?>? touch;
  final List<ValueNotifier<bool>> inks;
  final bool apart;

  @override
  RenderGlass createRenderObject(BuildContext context) {
    final glass = RenderGlass(
      look ?? GlassLook.of(context),
      apart ? null : GlassGroup._of(context),
    );
    _fill(context, glass);
    return glass;
  }

  @override
  void updateRenderObject(BuildContext context, RenderGlass renderObject) =>
      _fill(context, renderObject);

  void _fill(BuildContext context, RenderGlass glass) => glass.update(
    look: look ?? GlassLook.of(context),
    cluster: apart ? null : GlassGroup._of(context),
    backdrop: apart ? null : BackdropGroup.of(context)?.backdropKey,
    shapes: shapes,
    melt: melt,
    presence: presence,
    motion: motion,
    touch: touch,
    inks: inks,
    ground: GroundSheet.of(context),
    still: MediaQuery.maybeDisableAnimationsOf(context) ?? false,
  );
}

class GlassGroup extends StatefulWidget {
  const GlassGroup({required this.child, super.key});
  final Widget child;

  static GlassCluster? _of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<_Cluster>()?.cluster;

  @override
  State<GlassGroup> createState() => _GlassGroupState();
}

class _GlassGroupState extends State<GlassGroup> {
  final cluster = GlassCluster();

  @override
  Widget build(BuildContext context) {
    if (GlassGroup._of(context) != null) return widget.child;
    return _Cluster(
      cluster,
      child: _Ground(cluster, GlassLook.of(context), child: widget.child),
    );
  }
}

class _Cluster extends InheritedWidget {
  const _Cluster(this.cluster, {required super.child});
  final GlassCluster cluster;

  @override
  bool updateShouldNotify(_Cluster old) => old.cluster != cluster;
}

class GlassCluster {
  final _members = <RenderGlass>{};
  RenderObject? _ground;

  void _changed() {
    final ground = _ground;
    if (ground != null && ground.attached) ground.markNeedsPaint();
  }
}

class _Ground extends SingleChildRenderObjectWidget {
  const _Ground(this.cluster, this.look, {super.child});
  final GlassCluster cluster;
  final GlassLook look;

  @override
  _RenderGround createRenderObject(BuildContext context) =>
      _RenderGround(cluster, look);

  @override
  void updateRenderObject(BuildContext context, _RenderGround renderObject) =>
      renderObject.look = look;
}

class _RenderGround extends RenderProxyBox {
  _RenderGround(this.cluster, this._look) {
    cluster._ground = this;
  }
  final GlassCluster cluster;
  final _painter = _GlassPainter();

  GlassLook _look;
  set look(GlassLook value) {
    if (value == _look) return;
    _look = value;
    markNeedsPaint();
    markNeedsCompositingBitsUpdate();
  }

  @override
  bool get alwaysNeedsCompositing => _look.fill == null;

  @override
  void paint(PaintingContext context, Offset offset) {
    final shapes = <GlassShape>[];
    var melt = 0.0;
    GlassTouch? touch;
    for (final member in cluster._members) {
      if (!member.attached || !member.hasSize) continue;
      final place = member.getTransformTo(this);
      final scale = place.getMaxScaleOnAxis();
      for (final shape in member.shown) {
        shapes.add(
          GlassShape(
            MatrixUtils.transformRect(place, shape.box),
            shape.radius * scale,
            presence: shape.presence,
            tone: shape.tone,
          ),
        );
      }
      final joined = member._melt?.call() ?? 0;
      if (joined > melt) melt = joined;
      if (member._touch?.value case final pressed?) {
        touch = GlassTouch(
          MatrixUtils.transformPoint(place, pressed.place),
          pressed.strength,
        );
      }
    }
    _painter.paint(
      context,
      offset,
      shapes,
      _look,
      melt: melt,
      touch: touch,
      backdrop: null,
    );
    super.paint(context, offset);
  }

  @override
  void attach(PipelineOwner owner) {
    super.attach(owner);
    GlassBend.ready.addListener(markNeedsPaint);
  }

  @override
  void detach() {
    GlassBend.ready.removeListener(markNeedsPaint);
    super.detach();
  }

  @override
  void dispose() {
    _painter.dispose();
    super.dispose();
  }
}

class RenderGlass extends RenderProxyBox implements GroundWatcher {
  RenderGlass(this._look, this._cluster);
  GlassLook _look;
  late List<GlassShape> Function(Size) _shapes;
  double Function()? _melt, _presence;
  Listenable? _motion;
  ValueNotifier<GlassTouch?>? _touch;
  BackdropKey? _backdrop;
  GlassCluster? _cluster;
  GroundView? _ground;
  List<ValueNotifier<bool>> _inks = const [];
  var _still = false;
  final _moods = <GlassMood>[];
  Duration? _looked, _sampled;
  final _painter = _GlassPainter();

  static const _every = Duration(milliseconds: 40);

  void update({
    required GlassLook look,
    required GlassCluster? cluster,
    required BackdropKey? backdrop,
    required List<GlassShape> Function(Size) shapes,
    required double Function()? melt,
    required double Function()? presence,
    required Listenable? motion,
    required ValueNotifier<GlassTouch?>? touch,
    required List<ValueNotifier<bool>> inks,
    required GroundView? ground,
    required bool still,
  }) {
    if (look.bends) GlassBend.prepare();
    if (attached) _listen(false);
    if (look != _look) _moods.clear();
    _look = look;
    _inks = inks;
    _ground = ground;
    _still = still;
    _backdrop = backdrop;
    _shapes = shapes;
    _melt = melt;
    _presence = presence;
    _motion = motion;
    _touch = touch;
    _cluster = cluster;
    if (attached) _listen(true);
    markNeedsCompositingBitsUpdate();
    markNeedsPaint();
  }

  GlassMood _mood(int i) {
    while (_moods.length <= i) {
      _moods.add(GlassMood(rest: _look.rest, pale: _look.pale));
    }
    return _moods[i];
  }

  @override
  void look(GroundView view, Duration now) {
    if (!_look.turns || !attached || !hasSize) return;
    final sheet = view.box;
    if (sheet == null) return;
    final since = _looked == null ? Duration.zero : now - _looked!;
    _looked = now;
    final shapes = _shapes(size);
    final sampled = _sampled;
    if (sampled == null || now - sampled >= _every || now < sampled) {
      _sampled = now;
      final place = getTransformTo(sheet);
      for (final (i, shape) in shapes.indexed) {
        if (shape.box.shortestSide <= .5) continue;
        final area = MatrixUtils.transformRect(place, shape.box);
        final grey = view.greyUnder(area);
        _mood(i).see(
          grey?.page ?? _look.rest,
          veiled: grey?.seen,
          turning: GlassTone.largeness(shape.box.shortestSide) > .5
              ? null
              : _look.turning,
        );
      }
    }
    var changed = false;
    for (final (i, mood) in _moods.indexed) {
      if (mood.step(since, still: _still)) changed = true;
      if (i < _inks.length) _inks[i].value = mood.paleness > .5;
    }
    if (changed) markNeedsPaint();
  }

  List<GlassShape> get shown {
    final presence = (_presence?.call() ?? 1).clamp(0.0, 1.0);
    if (presence < .004) return const [];
    return [
      for (final (i, shape) in _shapes(size).indexed)
        if (shape.box.shortestSide > .5)
          GlassShape(
            shape.box,
            shape.radius.clamp(0, shape.box.shortestSide / 2),
            presence: shape.presence * presence,
            tone: _look.phone == null ? null : _tone(i, shape),
          ),
    ];
  }

  GlassTone _tone(int i, GlassShape shape) {
    final mood = _mood(i);
    return _look.toneOf(
      mean: mood.mean,
      seen: mood.seen,
      paleness: mood.shown,
      shortestSide: shape.box.shortestSide,
    );
  }

  void _listen(bool on) {
    for (final source in [_motion, _touch, GlassBend.ready]) {
      if (on) {
        source?.addListener(markNeedsPaint);
      } else {
        source?.removeListener(markNeedsPaint);
      }
    }
    if (on) {
      _ground?.add(this);
      _cluster?._members.add(this);
    } else {
      _ground?.remove(this);
      _cluster?._members.remove(this);
    }
    _cluster?._changed();
  }

  @override
  void markNeedsPaint() {
    super.markNeedsPaint();
    _cluster?._changed();
  }

  @override
  void attach(PipelineOwner owner) {
    super.attach(owner);
    _listen(true);
  }

  @override
  void detach() {
    _listen(false);
    super.detach();
  }

  @override
  void dispose() {
    _painter.dispose();
    super.dispose();
  }

  @override
  bool get alwaysNeedsCompositing => _cluster == null && _look.fill == null;

  @override
  void paint(PaintingContext context, Offset offset) {
    if (_cluster == null) {
      _painter.paint(
        context,
        offset,
        shown,
        _look,
        melt: _melt?.call() ?? 0,
        touch: _touch?.value,
        backdrop: _backdrop,
      );
    }
    super.paint(context, offset);
  }
}

class _GlassPainter {
  final _bent = <LayerHandle<BentGlassLayer>>[];
  final _windows = <LayerHandle<ClipRectLayer>>[];
  final _frosted = LayerHandle<BackdropFilterLayer>();
  final _outline = LayerHandle<ClipPathLayer>();
  final _pieces =
      <(LayerHandle<ClipPathLayer>, LayerHandle<BackdropFilterLayer>)>[];
  GlassLook? _frostedLook;
  ui.ImageFilter? _frost;

  void dispose() {
    for (final handle in _bent) {
      handle.layer = null;
    }
    for (final handle in _windows) {
      handle.layer = null;
    }
    for (final (outline, frosted) in _pieces) {
      outline.layer = null;
      frosted.layer = null;
    }
    _frosted.layer = null;
    _outline.layer = null;
  }

  void paint(
    PaintingContext context,
    Offset offset,
    List<GlassShape> shapes,
    GlassLook look, {
    required double melt,
    required GlassTouch? touch,
    required BackdropKey? backdrop,
  }) {
    if (shapes.isEmpty) return;
    final program = GlassBend.ready.value;
    if (!look.bends || program == null) {
      return _paint(context, offset, shapes, look, touch, backdrop);
    }
    for (var first = 0; first < shapes.length; first += GlassBend.most) {
      final last = first + GlassBend.most;
      final part = shapes.sublist(
        first,
        last > shapes.length ? shapes.length : last,
      );
      final slot = first ~/ GlassBend.most;
      _soften(context, offset, part, first);
      if (_bent.length <= slot) {
        _bent.add(LayerHandle());
        _windows.add(LayerHandle());
      }
      var layer = _bent[slot].layer;
      if (layer == null || layer.program != program) {
        _bent[slot].layer = layer = BentGlassLayer(program);
      }
      layer
        ..look = look
        ..shapes = part
        ..origin = offset
        ..melt = melt
        ..touch = touch
        ..backdrop = backdrop;
      final glass = layer;
      _windows[slot].layer = context.pushClipRect(
        true,
        offset,
        look.reach(_around(part)),
        (context, _) => context.addLayer(glass),
        oldLayer: _windows[slot].layer,
      );
    }
  }

  void _soften(
    PaintingContext context,
    Offset offset,
    List<GlassShape> shapes,
    int first,
  ) {
    for (final (i, shape) in shapes.indexed) {
      final before = GlassLook.before(shape.tone?.blur ?? 0) * shape.presence;
      if (before < .5) continue;
      _clipped(
        context,
        offset,
        shape,
        first + i,
        ui.ImageFilter.blur(
          sigmaX: before,
          sigmaY: before,
          tileMode: TileMode.clamp,
        ),
        null,
      );
    }
  }

  void _clipped(
    PaintingContext context,
    Offset offset,
    GlassShape shape,
    int slot,
    ui.ImageFilter filter,
    BackdropKey? backdrop,
  ) {
    while (_pieces.length <= slot) {
      _pieces.add((LayerHandle(), LayerHandle()));
    }
    final (outline, frosted) = _pieces[slot];
    final layer = frosted.layer ??= BackdropFilterLayer();
    layer
      ..filter = filter
      ..backdropKey = backdrop;
    final path = Path()..addRSuperellipse(shape.outline(Offset.zero));
    outline.layer = context.pushClipPath(
      true,
      offset,
      path.getBounds(),
      path,
      (context, _) => context.addLayer(layer),
      oldLayer: outline.layer,
    );
  }

  Rect _around(List<GlassShape> shapes) => shapes
      .skip(1)
      .fold(shapes.first.box, (area, shape) => area.expandToInclude(shape.box));

  void _paint(
    PaintingContext context,
    Offset offset,
    List<GlassShape> shapes,
    GlassLook look,
    GlassTouch? touch,
    BackdropKey? backdrop,
  ) {
    if (look.phone != null) {
      return _phone(context, offset, shapes, look, touch, backdrop);
    }
    for (final shape in shapes) {
      final edge = shape.outline(offset);
      final canvas = context.canvas
        ..save()
        ..clipPath(
          Path()
            ..fillType = PathFillType.evenOdd
            ..addRect(edge.outerRect.inflate(60))
            ..addRSuperellipse(edge),
        );
      for (final shadow in GlassLook.shadows) {
        canvas.drawRSuperellipse(
          edge.shift(shadow.offset),
          shadow.toPaint()
            ..color = shadow.color.withValues(
              alpha: shadow.color.a * shape.presence,
            ),
        );
      }
      canvas.restore();
      if (look.fill case final fill?) {
        canvas.drawRSuperellipse(
          edge,
          Paint()..color = fill.withValues(alpha: fill.a * shape.presence),
        );
      }
    }
    if (look.fill == null) {
      final path = Path();
      for (final shape in shapes) {
        if (shape.presence > .5) {
          path.addRSuperellipse(shape.outline(Offset.zero));
        }
      }
      if (_frostedLook != look) {
        _frostedLook = look;
        _frost = look.frost();
      }
      final layer = _frosted.layer ??= BackdropFilterLayer();
      layer
        ..filter = _frost
        ..backdropKey = backdrop;
      _outline.layer = context.pushClipPath(
        true,
        offset,
        path.getBounds(),
        path,
        (context, _) => context.addLayer(layer),
        oldLayer: _outline.layer,
      );
    }
    for (final shape in shapes) {
      _face(context.canvas, shape, offset, look, touch);
    }
  }

  void _phone(
    PaintingContext context,
    Offset offset,
    List<GlassShape> shapes,
    GlassLook look,
    GlassTouch? touch,
    BackdropKey? backdrop,
  ) {
    const reach = GlassForm.shadeOutside * 1.6;
    for (final (i, shape) in shapes.indexed) {
      final tone = shape.tone!;
      final edge = shape.outline(offset);
      context.canvas
        ..save()
        ..clipPath(
          Path()
            ..fillType = PathFillType.evenOdd
            ..addRect(edge.outerRect.inflate(reach + GlassForm.shadeDrop))
            ..addRSuperellipse(edge),
        )
        ..drawRSuperellipse(
          edge.shift(const Offset(0, GlassForm.shadeDrop)),
          Paint()
            ..color = Color.fromRGBO(0, 0, 0, tone.shade * shape.presence)
            ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 13),
        )
        ..restore();
      if (look.fill case final fill?) {
        context.canvas.drawRSuperellipse(
          edge,
          Paint()..color = fill.withValues(alpha: fill.a * shape.presence),
        );
      } else if (shape.presence > .5) {
        _clipped(context, offset, shape, i, GlassLook.frosted(tone), backdrop);
      }
      final canvas = context.canvas;
      if (touch != null) {
        canvas.drawRSuperellipse(
          edge,
          Paint()
            ..shader = ui.Gradient.radial(touch.place + offset, 82, [
              Color.fromRGBO(255, 255, 255, touch.strength),
              const Color(0x00ffffff),
            ]),
        );
      }
      final under = (tone.body + tone.gain * look.rest).clamp(0.0, .96);
      final lit = (tone.rim + tone.shine * under) / (1 - under);
      canvas.drawRSuperellipse(
        shape.outline(offset, by: .5),
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = GlassForm.rimWidth
          ..color = Color.fromRGBO(
            255,
            255,
            255,
            (lit * .72).clamp(0.0, 1.0) * shape.presence,
          ),
      );
    }
  }

  void _face(
    Canvas canvas,
    GlassShape shape,
    Offset offset,
    GlassLook look,
    GlassTouch? touch,
  ) {
    final edge = shape.outline(offset);
    final box = edge.outerRect;
    if (look.tint case final colors?) {
      canvas.drawRSuperellipse(
        edge,
        Paint()
          ..shader = LinearGradient(
            begin: Alignment.topLeft,
            end: Alignment.bottomRight,
            colors: colors,
          ).createShader(box),
      );
    }
    if (touch != null) {
      canvas.drawRSuperellipse(
        edge,
        Paint()
          ..shader = ui.Gradient.radial(touch.place + offset, 82, [
            Color.fromRGBO(255, 255, 255, touch.strength),
            const Color(0x00ffffff),
          ]),
      );
    }
    canvas.drawRSuperellipse(
      shape.outline(offset, by: .5),
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = look.fill == null ? .85 : 1.2
        ..shader = LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: [
            for (final share in look.edge)
              look.line.withValues(alpha: share * shape.presence),
          ],
        ).createShader(box),
    );
  }
}
