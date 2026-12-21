import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

import 'tab_refraction.dart';

class PhoneTabInk extends SingleChildRenderObjectWidget {
  const PhoneTabInk({
    this.program,
    required this.glass,
    required this.shift,
    required this.lift,
    required super.child,
    super.key,
  });

  final ui.FragmentProgram? program;
  final Size glass;
  final double shift, lift;

  double _ratio(BuildContext context) =>
      (MediaQuery.devicePixelRatioOf(context) * 1.15).clamp(2.0, 3.5);

  @override
  RenderProxyBox createRenderObject(BuildContext context) =>
      _BentInk(glass, shift, lift, _ratio(context), program);

  @override
  void updateRenderObject(BuildContext context, RenderProxyBox renderObject) =>
      (renderObject as _BentInk).update(
        glass,
        shift,
        lift,
        _ratio(context),
        program,
      );
}

class _InkContext extends PaintingContext {
  _InkContext(this.canvas, Size size)
    : super(ContainerLayer(), Offset.zero & size);

  @override
  final Canvas canvas;
}

class _BentInk extends RenderProxyBox {
  _BentInk(this.glass, this.shift, this.lift, this.ratio, this.program);

  Size glass;
  double shift, lift, ratio;
  ui.FragmentProgram? program;
  TabRefraction? _refraction;
  ui.Image? _ink;
  ui.ImageShader? _texture;

  void update(
    Size next,
    double dx,
    double height,
    double density,
    ui.FragmentProgram? effect,
  ) {
    if (ratio != density || program != effect) _clear();
    program = effect;
    glass = next;
    shift = dx;
    lift = height;
    ratio = density;
    super.markNeedsPaint();
  }

  void _clear() {
    _refraction?.dispose();
    _refraction = null;
    _texture?.dispose();
    _texture = null;
    _ink?.dispose();
    _ink = null;
  }

  @override
  void dispose() {
    _clear();
    super.dispose();
  }

  @override
  void markNeedsPaint() {
    _clear();
    super.markNeedsPaint();
  }

  @override
  void performLayout() {
    super.performLayout();
    _clear();
  }

  void _capture(RenderBox box) {
    final recorder = ui.PictureRecorder();
    final canvas = Canvas(recorder)..scale(ratio);
    final context = _InkContext(canvas, size);
    context.paintChild(box, Offset.zero);
    final picture = recorder.endRecording();
    try {
      final ink = picture.toImageSync(
        (size.width * ratio).ceil(),
        (size.height * ratio).ceil(),
      );
      _ink = ink;
      final effect = program;
      if (effect != null) {
        _refraction = TabRefraction(effect, ink, ratio);
        return;
      }
      _texture = ui.ImageShader(
        ink,
        TileMode.decal,
        TileMode.decal,
        Matrix4.identity().storage,
        filterQuality: FilterQuality.low,
      );
    } finally {
      picture.dispose();
    }
  }

  @override
  void paint(PaintingContext context, Offset offset) {
    final box = child;
    if (box == null || size.isEmpty) return;
    if (box.needsCompositing || lift == 0 || shift.abs() < 2) {
      super.paint(context, offset);
      return;
    }
    if (_ink == null) _capture(box);
    final canvas = context.canvas;
    canvas.save();
    canvas.translate(offset.dx, offset.dy);
    final refraction = _refraction;
    if (refraction != null) {
      refraction.paint(canvas, size, glass, shift, lift);
    } else {
      final mesh = _warp(size, glass, shift, lift, ratio);
      canvas.drawVertices(mesh, BlendMode.src, Paint()..shader = _texture);
      mesh.dispose();
    }
    canvas.restore();
  }
}

const int _cols = 24, _rows = 18;
final _indices = Uint16List.fromList([
  for (int y = 0; y < _rows; y++)
    for (int x = 0; x < _cols; x++)
      for (final v in const [0, 1, _cols + 1, 1, _cols + 2, _cols + 1])
        y * (_cols + 1) + x + v,
]);

ui.Vertices _warp(
  Size size,
  Size glass,
  double shift,
  double lift,
  double ratio,
) {
  final points = Float32List((_cols + 1) * (_rows + 1) * 2);
  final uv = Float32List(points.length);
  final radius = glass.shortestSide / 2;
  final flat = glass.width / 2 - radius;
  final edge = radius * .44;
  final strength = lift * (shift.abs() / 14).clamp(0.0, 1.0);
  var i = 0;
  for (int row = 0; row <= _rows; row++) {
    final y = size.height * row / _rows;
    final dy = y - size.height / 2;
    for (int col = 0; col <= _cols; col++) {
      final x = size.width * col / _cols;
      final dx = x - size.width / 2 - shift;
      final nx = dx - dx.clamp(-flat, flat);
      final length = math.sqrt(nx * nx + dy * dy);
      final angle = ((length - radius + edge) / edge).clamp(0.0, 1.0);
      final bend = 4.6 * strength * angle * angle / math.max(length, 1);
      uv[i] = x * ratio;
      points[i++] = x + nx * bend;
      uv[i] = y * ratio;
      points[i++] = y + dy * bend;
    }
  }
  return ui.Vertices.raw(
    ui.VertexMode.triangles,
    points,
    textureCoordinates: uv,
    indices: _indices,
  );
}
