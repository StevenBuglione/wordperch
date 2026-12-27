import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';

import '../domain/glass_tone.dart';
import 'glass_layer.dart';
import 'glass_look.dart';
import 'glass_shadow.dart';

export 'glass_layer.dart' show GlassShape, GlassTouch;

class GlassPane extends SingleChildRenderObjectWidget {
  const GlassPane({
    required this.shapes,
    this.look,
    this.motion,
    this.melt,
    this.presence,
    this.touch,
    this.mark,
    this.apart = false,
    super.child,
    super.key,
  });

  final List<GlassShape> Function(Size size) shapes;
  final GlassLook? look;
  final double Function()? melt, presence;
  final Listenable? motion;
  final ValueNotifier<GlassTouch?>? touch;
  final GlassShape? Function(Size size)? mark;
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

  void _fill(BuildContext context, RenderGlass glass) => glass
    ..host = context
    ..update(
      look: look ?? GlassLook.of(context),
      cluster: apart ? null : GlassGroup._of(context),
      backdrop: apart ? null : BackdropGroup.of(context)?.backdropKey,
      shapes: shapes,
      melt: melt,
      presence: presence,
      motion: motion,
      touch: touch,
      mark: mark,
    );
}

class GlassGroup extends StatefulWidget {
  const GlassGroup({required this.child, super.key});
  final Widget child;

  static Widget leave({required Widget child}) => _Cluster(null, child: child);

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
  final GlassCluster? cluster;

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
  late final _painter = _GlassPainter(this);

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
    GlassShape? mark;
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
            frost: shape.frost,
            body: shape.body,
          ),
        );
      }
      if (member._marked case final chosen?) {
        mark = GlassShape(
          MatrixUtils.transformRect(place, chosen.box),
          chosen.radius * scale,
          presence: chosen.presence,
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
      mark: mark,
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

class RenderGlass extends RenderProxyBox {
  RenderGlass(this._look, this._cluster);
  static final _standing = <RenderGlass>{};
  static Iterable<RenderGlass> get standing => _standing;
  late BuildContext host;
  GlassLook _look;
  late List<GlassShape> Function(Size) _shapes;
  double Function()? _melt, _presence;
  GlassShape? Function(Size)? _mark;
  Listenable? _motion;
  ValueNotifier<GlassTouch?>? _touch;
  BackdropKey? _backdrop;
  GlassCluster? _cluster;
  late final _painter = _GlassPainter(this);

  void update({
    required GlassLook look,
    required GlassCluster? cluster,
    required BackdropKey? backdrop,
    required List<GlassShape> Function(Size) shapes,
    required double Function()? melt,
    required double Function()? presence,
    required Listenable? motion,
    required ValueNotifier<GlassTouch?>? touch,
    required GlassShape? Function(Size)? mark,
  }) {
    if (look.bends) GlassBend.prepare();
    if (attached) _listen(false);
    _look = look;
    _backdrop = backdrop;
    _shapes = shapes;
    _melt = melt;
    _presence = presence;
    _motion = motion;
    _touch = touch;
    _mark = mark;
    _cluster = cluster;
    if (attached) _listen(true);
    markNeedsCompositingBitsUpdate();
    markNeedsPaint();
  }

  GlassShape? get _marked => _mark?.call(size);

  List<GlassShape> get shown {
    final presence = (_presence?.call() ?? 1).clamp(0.0, 1.0);
    if (presence < .004) return const [];
    return [
      for (final shape in _shapes(size))
        if (shape.box.shortestSide > .5)
          GlassShape(
            shape.box,
            shape.radius.clamp(0, shape.box.shortestSide / 2),
            presence: shape.presence * presence,
            frost: shape.frost,
            body: shape.body,
          ),
    ];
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
      _cluster?._members.add(this);
    } else {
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
    _standing.add(this);
    _listen(true);
  }

  @override
  void detach() {
    _standing.remove(this);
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
        mark: _marked,
        backdrop: _backdrop,
      );
    }
    super.paint(context, offset);
  }
}

class _GlassPainter {
  _GlassPainter(this._pane);
  final RenderObject _pane;
  final _bent = <LayerHandle<BentGlassLayer>>[];
  final _own = BackdropKey();
  final _frosted = LayerHandle<BackdropFilterLayer>();
  final _outline = LayerHandle<ClipPathLayer>();
  final _pieces =
      <
        (LayerHandle<ClipRSuperellipseLayer>, LayerHandle<BackdropFilterLayer>)
      >[];
  final _painted = <(Size, double)>[];
  bool _settling = false;
  GlassLook? _frostedLook;
  ui.ImageFilter? _frost;

  void dispose() {
    for (final handle in _bent) {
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
    required GlassShape? mark,
    required BackdropKey? backdrop,
  }) {
    if (shapes.isEmpty) return;
    final program = GlassBend.ready.value;
    if (!look.bends || program == null) {
      return _paint(context, offset, shapes, look, touch, backdrop);
    }
    var slot = 0;
    for (var first = 0; first < shapes.length; first += GlassBend.most) {
      final last = first + GlassBend.most;
      final part = shapes.sublist(
        first,
        last > shapes.length ? shapes.length : last,
      );
      BentGlassLayer? before;
      for (final (pass, sizes) in BentGlassLayer.passes(look, part)) {
        if (_bent.length <= slot) _bent.add(LayerHandle());
        var layer = _bent[slot].layer;
        if (layer == null || layer.program != program || layer.pass != pass) {
          _bent[slot].layer = layer = BentGlassLayer(program, pass);
        }
        layer
          ..look = look
          ..sizes = sizes
          ..shapes = part
          ..beside = before
          ..origin = offset
          ..melt = melt
          ..touch = touch
          ..mark = mark
          ..backdrop = backdrop ?? _own;
        context.addLayer(layer);
        before = layer;
        slot++;
      }
    }
  }

  bool _moves(int slot, Size size, double radius) {
    final now = (size, radius);
    if (_painted.length <= slot) {
      _painted.add(now);
      return false;
    }
    final moves = _painted[slot] != now;
    _painted[slot] = now;
    if (moves && !GlassShadow.even(size, radius)) _settle();
    return moves;
  }

  void _settle() {
    if (_settling) return;
    _settling = true;
    SchedulerBinding.instance.addPostFrameCallback((_) {
      _settling = false;
      if (_pane.attached) _pane.markNeedsPaint();
    });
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
    final edge = shape.outline(Offset.zero);
    outline.layer = context.pushClipRSuperellipse(
      true,
      offset,
      edge.outerRect,
      edge,
      (context, _) => context.addLayer(layer),
      oldLayer: outline.layer,
    );
  }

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
    for (final (i, shape) in shapes.indexed) {
      final tone = shape.largeness > .5 ? look.large : look.small;
      final edge = shape.outline(offset);
      GlassShadow.paint(
        context.canvas,
        edge.outerRect,
        shape.radius,
        tone.shade * shape.presence,
        moving: _moves(i, shape.box.size, shape.radius),
      );
      if (shape.presence > .5) {
        _clipped(context, offset, shape, i, look.frosted(tone), backdrop);
      }
      final canvas = context.canvas;
      if (touch != null) {
        canvas.drawPath(
          Path()..addRSuperellipse(edge),
          Paint()
            ..shader = ui.Gradient.radial(touch.place + offset, 82, [
              Color.fromRGBO(255, 255, 255, touch.strength),
              const Color(0x00ffffff),
            ]),
        );
      }
      _rim(canvas, shape, offset, look, tone);
    }
  }

  static const _drawn = .4;
  static const _steps = [0.0, .1, .2, .35, .5, .7, 1.0];

  void _rim(
    Canvas canvas,
    GlassShape shape,
    Offset offset,
    GlassLook look,
    GlassTone tone,
  ) {
    final box = shape.box.shift(offset);
    final middle = tone.over(.5);
    final light = GlassForm.rim + GlassForm.shine * middle;
    final round = math.max(1.0, shape.radius);
    ui.Shader around(
      Color color,
      double Function(double across) strength, {
      required bool upright,
    }) {
      final long = upright ? box.height : box.width;
      final reach = math.min(.5, round / long);
      final ends = [
        for (final step in _steps)
          color.withValues(
            alpha: (strength((1 - step) * (1 - step)) * shape.presence).clamp(
              0,
              1,
            ),
          ),
      ];
      return LinearGradient(
        begin: upright ? Alignment.topCenter : Alignment.centerLeft,
        end: upright ? Alignment.bottomCenter : Alignment.centerRight,
        colors: [...ends, ...ends.reversed],
        stops: [
          for (final step in _steps) step * reach,
          for (final step in _steps.reversed) 1 - step * reach,
        ],
      ).createShader(box);
    }

    final over = look.pale ? GlassForm.dayLineOver * _drawn : 0.0;
    for (var inside = .5; inside < 3; inside++) {
      final glow = GlassForm.glowAt(inside) * light;
      canvas.drawPath(
        Path()..addRSuperellipse(shape.outline(offset, by: inside)),
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 1
          ..blendMode = BlendMode.plus
          ..shader = around(
            const Color(0xffffffff),
            (across) => glow * GlassForm.lightAt(across),
            upright: true,
          ),
      );
    }
    canvas.drawPath(
      Path()
        ..addRSuperellipse(shape.outline(offset, by: -GlassForm.lineWidth / 4)),
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = GlassForm.lineWidth / 2
        ..shader = around(
          const Color(0xff000000),
          (across) => over + (GlassForm.line * _drawn - over) * across,
          upright: false,
        ),
    );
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
      canvas.drawPath(
        Path()..addRSuperellipse(edge),
        Paint()
          ..shader = LinearGradient(
            begin: Alignment.topLeft,
            end: Alignment.bottomRight,
            colors: colors,
          ).createShader(box),
      );
    }
    if (touch != null) {
      canvas.drawPath(
        Path()..addRSuperellipse(edge),
        Paint()
          ..shader = ui.Gradient.radial(touch.place + offset, 82, [
            Color.fromRGBO(255, 255, 255, touch.strength),
            const Color(0x00ffffff),
          ]),
      );
    }
    canvas.drawPath(
      Path()..addRSuperellipse(shape.outline(offset, by: .5)),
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
