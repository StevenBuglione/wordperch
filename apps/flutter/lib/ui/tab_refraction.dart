import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';

class TabRefraction {
  TabRefraction(ui.FragmentProgram program, ui.Image image, double ratio)
    : _image = image,
      _shader = program.fragmentShader()
        ..setFloat(2, ratio / image.width)
        ..setFloat(3, ratio / image.height);

  static final ready = _load();

  static Future<ui.FragmentProgram?> _load() async {
    try {
      final program = await ui.FragmentProgram.fromAsset(
        'shaders/tab_ink.frag',
      );
      if (!kIsWeb && defaultTargetPlatform == TargetPlatform.iOS) {
        await _warm(program);
      }
      return program;
    } on Object catch (error) {
      debugPrint('Tab refraction unavailable. Using mesh. $error');
      return null;
    }
  }

  static Future<void> _warm(ui.FragmentProgram program) async {
    const size = ui.Size.square(8);
    final source = ui.PictureRecorder();
    ui.Canvas(source).drawColor(const ui.Color(0xffffffff), ui.BlendMode.src);
    final ink = await _raster(source);
    try {
      final effect = TabRefraction(program, ink, 1);
      try {
        final target = ui.PictureRecorder();
        effect.paint(ui.Canvas(target), size, size, 3, 1);
        (await _raster(target)).dispose();
      } finally {
        effect.dispose();
      }
    } finally {
      ink.dispose();
    }
  }

  static Future<ui.Image> _raster(ui.PictureRecorder recorder) async {
    final picture = recorder.endRecording();
    try {
      return await picture.toImage(8, 8);
    } finally {
      picture.dispose();
    }
  }

  final ui.Image _image;
  final ui.FragmentShader _shader;

  void paint(
    ui.Canvas canvas,
    ui.Size size,
    ui.Size glass,
    double shift,
    double lift,
  ) {
    _shader
      ..setFloat(0, size.width)
      ..setFloat(1, size.height)
      ..setFloat(4, glass.width / 2)
      ..setFloat(5, glass.height / 2)
      ..setFloat(6, shift)
      ..setFloat(7, lift * (shift.abs() / 14).clamp(0.0, 1.0))
      ..setImageSampler(0, _image, filterQuality: ui.FilterQuality.low);
    canvas.drawRect(
      (ui.Offset.zero & size).inflate(5),
      ui.Paint()..shader = _shader,
    );
  }

  void dispose() => _shader.dispose();
}
