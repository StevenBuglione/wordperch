import 'dart:ui' as ui;

import 'package:flutter/rendering.dart' show PaintingContextCallback;
import 'package:material_ui/material_ui.dart';

import '../domain/curl_shape.dart';
import '../ui/glass_layer.dart';

class PageCurl extends SnapshotPainter {
  PageCurl(this.motion) {
    motion.addListener(notifyListeners);
    paper.addListener(notifyListeners);
  }
  static final paper = ShaderSource('shaders/curl.frag', canvas: true);

  final Listenable motion;
  double turn = 0, grip = .72;
  bool mirrored = false;
  Color back = Colors.white;

  ui.FragmentShader? _shader;
  ui.FragmentProgram? _from;

  ui.FragmentShader? get _ready {
    final program = paper.value;
    if (program == null) return null;
    if (program != _from) {
      _shader?.dispose();
      _from = program;
      _shader = program.fragmentShader();
    }
    return _shader;
  }

  @override
  void paint(
    PaintingContext context,
    Offset offset,
    Size size,
    PaintingContextCallback painter,
  ) => painter(context, offset);

  @override
  void paintSnapshot(
    PaintingContext context,
    Offset offset,
    Size size,
    ui.Image image,
    Size sourceSize,
    double pixelRatio,
  ) {
    final shader = _ready;
    final canvas = context.canvas
      ..save()
      ..translate(offset.dx, offset.dy);
    if (shader == null) {
      canvas
        ..translate(-size.width * turn, 0)
        ..drawImageRect(
          image,
          Offset.zero & sourceSize,
          Offset.zero & size,
          Paint(),
        )
        ..restore();
      return;
    }
    final dark = back.computeLuminance() < .2;
    final shape = CurlShape(
      width: size.width,
      height: size.height,
      turn: turn,
      grip: grip,
    );
    var at = 0;
    for (final value in [
      size.width,
      size.height,
      shape.axis,
      shape.tilt,
      shape.radius,
      if (mirrored) 1.0 else 0.0,
      1 / pixelRatio,
      shape.shade * (dark ? 1 : .72),
      back.r,
      back.g,
      back.b,
    ]) {
      shader.setFloat(at++, value);
    }
    shader.setImageSampler(0, image, filterQuality: FilterQuality.low);
    canvas
      ..drawRect(Offset.zero & size, Paint()..shader = shader)
      ..restore();
  }

  @override
  void dispose() {
    motion.removeListener(notifyListeners);
    paper.removeListener(notifyListeners);
    _shader?.dispose();
    super.dispose();
  }

  @override
  bool shouldRepaint(PageCurl old) => true;
}
