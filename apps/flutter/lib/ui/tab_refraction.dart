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
      return await ui.FragmentProgram.fromAsset('shaders/tab_ink.frag');
    } on Object catch (error) {
      debugPrint('Tab refraction unavailable. Using mesh. $error');
      return null;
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
