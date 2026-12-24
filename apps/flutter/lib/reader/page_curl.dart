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
  static final paper = ShaderSource(
    'shaders/curl.frag',
    canvas: true,
    rehearse: (program) async => [() => _drawOnce(program)],
  );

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
    _fold(
      shader,
      image,
      size,
      CurlShape(width: size.width, height: size.height, turn: turn, grip: grip),
      pixel: 1 / pixelRatio,
    );
    canvas
      ..drawRect(Offset.zero & size, Paint()..shader = shader)
      ..restore();
  }

  void _fold(
    ui.FragmentShader shader,
    ui.Image image,
    Size size,
    CurlShape shape, {
    required double pixel,
  }) {
    final dark = back.computeLuminance() < .2;
    var at = 0;
    for (final value in [
      size.width,
      size.height,
      shape.axis,
      shape.tilt,
      shape.radius,
      if (mirrored) 1.0 else 0.0,
      pixel,
      shape.shade * (dark ? 1 : .72),
      back.r,
      back.g,
      back.b,
    ]) {
      shader.setFloat(at++, value);
    }
    shader.setImageSampler(0, image, filterQuality: FilterQuality.low);
  }

  static Future<void> _drawOnce(ui.FragmentProgram program) async {
    const size = Size(32, 32);
    ui.Image drawn(Paint paint) {
      final recorder = ui.PictureRecorder();
      Canvas(recorder).drawRect(Offset.zero & size, paint);
      final picture = recorder.endRecording();
      final image = picture.toImageSync(32, 32);
      picture.dispose();
      return image;
    }

    final page = drawn(Paint());
    final shader = program.fragmentShader();
    final still = PageCurl(ChangeNotifier());
    still._fold(
      shader,
      page,
      size,
      CurlShape(width: 32, height: 32, turn: .4, grip: 1),
      pixel: 1,
    );
    final seen = drawn(Paint()..shader = shader);
    await seen.toByteData();
    still.dispose();
    seen.dispose();
    page.dispose();
    shader.dispose();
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
