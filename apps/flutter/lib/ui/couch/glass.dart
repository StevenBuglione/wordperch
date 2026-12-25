import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:material_ui/material_ui.dart';

import '../glass_layer.dart';
import '../glass_look.dart';
import '../tones.dart';
import 'glow.dart';
import 'glow_picture.dart';

class FlatGlass extends InheritedWidget {
  const FlatGlass(this.flat, {required super.child, super.key});
  final bool flat;

  static bool of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<FlatGlass>()?.flat ?? false;

  static bool at(BuildContext context) =>
      context.getInheritedWidgetOfExactType<FlatGlass>()?.flat ?? false;

  @override
  bool updateShouldNotify(FlatGlass old) => old.flat != flat;
}

class CouchGlass extends StatelessWidget {
  const CouchGlass({
    required this.child,
    this.radius = 100,
    this.presence = 1,
    this.mark,
    super.key,
  });
  final Widget child;
  final double radius, presence;
  final Rect? mark;

  static Color solid(Tones tones) =>
      Color.alphaBlend(tones.ink.withValues(alpha: .1), tones.canvas);

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final stage = CouchStage.of(context);
    if (FlatGlass.of(context) && tones == Tones.couch) {
      return DecoratedBox(
        decoration: presence <= 0
            ? const BoxDecoration()
            : BoxDecoration(
                color: solid(tones),
                borderRadius: BorderRadius.circular(radius),
                border: Border.all(color: tones.ink.withValues(alpha: .07)),
              ),
        child: child,
      );
    }
    if (stage == null || !tones.isDark || !GlassLook.clear(context)) {
      return DecoratedBox(
        decoration: BoxDecoration(
          color: solid(tones),
          borderRadius: BorderRadius.circular(radius),
          border: Border.all(
            width: 2,
            color: tones.ink.withValues(
              alpha: tones == Tones.contrast ? .8 : .24,
            ),
          ),
        ),
        child: child,
      );
    }
    return _Pane(stage, radius, presence, mark, child: child);
  }
}

class _Pane extends SingleChildRenderObjectWidget {
  const _Pane(this.stage, this.radius, this.presence, this.mark, {super.child});
  final CouchStageState stage;
  final double radius, presence;
  final Rect? mark;

  @override
  _RenderPane createRenderObject(BuildContext context) =>
      _RenderPane(stage, radius, presence, mark);

  @override
  void updateRenderObject(BuildContext context, _RenderPane renderObject) =>
      renderObject.change(stage, radius, presence, mark);
}

class _RenderPane extends RenderProxyBox {
  _RenderPane(this._stage, this._radius, this._presence, this._mark);
  CouchStageState _stage;
  double _radius, _presence;
  Rect? _mark;
  final _writers = <LayerHandle<BentGlassLayer>>[];
  final _shaders = <ui.FragmentShader>[];

  static const _point = 1.5;

  void change(
    CouchStageState stage,
    double radius,
    double presence,
    Rect? mark,
  ) {
    if (stage != _stage) {
      if (attached) _listen(false);
      _stage = stage;
      if (attached) _listen(true);
    }
    if (radius == _radius && presence == _presence && mark == _mark) return;
    _radius = radius;
    _presence = presence;
    _mark = mark;
    markNeedsPaint();
  }

  void _listen(bool on) {
    for (final source in [_stage.glow, GlassBend.ready]) {
      if (on) {
        source.addListener(markNeedsPaint);
      } else {
        source.removeListener(markNeedsPaint);
      }
    }
  }

  @override
  void attach(PipelineOwner owner) {
    super.attach(owner);
    GlassBend.prepare();
    _listen(true);
  }

  @override
  void detach() {
    _listen(false);
    super.detach();
  }

  @override
  void dispose() {
    for (final writer in _writers) {
      writer.layer = null;
    }
    for (final shader in _shaders) {
      shader.dispose();
    }
    super.dispose();
  }

  @override
  void paint(PaintingContext context, Offset offset) {
    if (_presence > 0) _glass(context.canvas, offset);
    super.paint(context, offset);
  }

  void _glass(Canvas canvas, Offset offset) {
    final room = _stage.room;
    final program = GlassBend.ready.value;
    final glow = _stage.glow;
    final now = glow.now;
    if (room == null || !room.hasSize || program == null || now == null) {
      return _plain(canvas, offset);
    }
    final place = getTransformTo(room);
    final corner = MatrixUtils.transformPoint(place, Offset.zero);
    final scale = place.getMaxScaleOnAxis();
    if (scale <= 0 || !corner.isFinite) return _plain(canvas, offset);
    final shape = _shape(Rect.fromLTWH(0, 0, size.width, size.height), corner);
    canvas
      ..save()
      ..translate(offset.dx - corner.dx, offset.dy - corner.dy);
    var slot = 0;
    final before = glow.amount < 1 ? glow.before : null;
    for (final (picture, strength) in [
      if (before != null) (before, 1.0),
      (now, before == null ? 1.0 : glow.amount),
    ]) {
      final shown = GlassShape(
        shape.box,
        shape.radius,
        presence: _presence * strength,
      );
      for (final (pass, sizes) in BentGlassLayer.passes(GlassLook.night, [
        shown,
      ])) {
        _draw(
          canvas,
          slot++,
          program,
          pass,
          sizes,
          shown,
          corner,
          picture,
          room.size,
        );
      }
    }
    canvas.restore();
  }

  GlassShape _shape(Rect box, Offset corner) => GlassShape(
    Rect.fromLTWH(
      (corner.dx + box.left) / _point,
      (corner.dy + box.top) / _point,
      box.width / _point,
      box.height / _point,
    ),
    _radius.clamp(0, box.shortestSide / 2) / _point,
  );

  void _draw(
    Canvas canvas,
    int slot,
    ui.FragmentProgram program,
    GlassPass pass,
    (double, double)? sizes,
    GlassShape shape,
    Offset corner,
    ui.Image picture,
    Size room,
  ) {
    if (_shaders.length <= slot) _shaders.add(program.fragmentShader());
    if (_writers.length <= slot) _writers.add(LayerHandle());
    final shader = _shaders[slot];
    var writer = _writers[slot].layer;
    if (writer == null || writer.pass != pass) {
      _writers[slot].layer = writer = BentGlassLayer(program, pass);
    }
    final marked = _mark;
    writer
      ..look = GlassLook.night
      ..sizes = sizes
      ..shapes = [shape]
      ..mark = marked == null ? null : _shape(marked, corner)
      ..write(shader, ScreenPlace(Matrix4.identity(), Offset.zero, 1));
    shader
      ..setFloat(0, room.width / _point)
      ..setFloat(1, room.height / _point)
      ..setFloat(2, 1)
      ..setImageSampler(0, picture);
    canvas
      ..save()
      ..scale(_point)
      ..drawRect(GlassLook.night.reach(shape.box), Paint()..shader = shader)
      ..restore();
  }

  void _plain(Canvas canvas, Offset offset) {
    final glow = _stage.glow;
    canvas.drawRRect(
      RRect.fromRectAndRadius(offset & size, Radius.circular(_radius)),
      Paint()
        ..color =
            (glow.now == null
                    ? CouchGlass.solid(Tones.couch)
                    : GlowPicture.pane)
                .withValues(alpha: _presence),
    );
  }
}
