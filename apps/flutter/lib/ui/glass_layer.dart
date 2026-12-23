import 'dart:async';
import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter/rendering.dart';

import 'glass_look.dart';

class GlassShape {
  const GlassShape(this.box, this.radius, {this.presence = 1});
  final Rect box;
  final double radius, presence;

  RSuperellipse outline(Offset at, {double by = 0}) =>
      RSuperellipse.fromRectAndRadius(
        box.shift(at).deflate(by),
        Radius.circular(math.max(0, radius - by)),
      );
}

class GlassBend {
  GlassBend._();

  static const most = 5;
  static final ready = ValueNotifier<ui.FragmentProgram?>(null);
  static bool _asked = false;

  static void prepare() {
    if (_asked || !ui.ImageFilter.isShaderFilterSupported) return;
    _asked = true;
    unawaited(_load());
  }

  static Future<void> _load() async {
    try {
      ready.value = await ui.FragmentProgram.fromAsset('shaders/glass.frag');
    } on Object catch (error) {
      debugPrint('Glass bending unavailable. $error');
    }
  }
}

class GlassTouch {
  const GlassTouch(this.place, this.strength);
  final Offset place;
  final double strength;
}

class BentGlassLayer extends ContainerLayer {
  BentGlassLayer(this.program) {
    append(_filter);
  }

  final ui.FragmentProgram program;
  final _filter = BackdropFilterLayer();
  late final _shader = program.fragmentShader();

  late GlassLook look;
  late List<GlassShape> shapes;
  Offset origin = Offset.zero;
  double melt = 0;
  GlassTouch? touch;
  BackdropKey? backdrop;

  @override
  bool get alwaysNeedsAddToScene => true;

  Matrix4 _toScreen() {
    final chain = <ContainerLayer>[this];
    for (var at = parent; at != null; at = at.parent) {
      chain.add(at);
    }
    final matrix = Matrix4.identity();
    for (var i = chain.length - 1; i > 0; i--) {
      chain[i].applyTransform(chain[i - 1], matrix);
    }
    return matrix;
  }

  @override
  void addToScene(ui.SceneBuilder builder) {
    final screen = _toScreen();
    final values = screen.storage;
    final scale = math.sqrt(values[0] * values[0] + values[1] * values[1]);
    if (scale <= 0 || !scale.isFinite) return;
    Offset place(Offset point) =>
        MatrixUtils.transformPoint(screen, point + origin) / scale;
    var at = 2;
    void put(double a, double b, double c, double d) {
      for (final value in [a, b, c, d]) {
        _shader.setFloat(at++, value);
      }
    }

    put(look.body, look.gain, look.room, look.pale ? 1 : 0);
    put(look.bend, GlassLook.band, look.softness, look.color);
    put(look.shade, GlassLook.shadeDrop, GlassLook.shadeSpread, 0);
    put(look.rim, GlassLook.rimWidth, look.shine, 0);
    final pressed = touch;
    final lit = pressed == null ? Offset.zero : place(pressed.place);
    put(lit.dx, lit.dy, 70, pressed?.strength ?? 0);
    put(scale, shapes.length.toDouble(), melt, 1);
    for (var i = 0; i < GlassBend.most; i++) {
      if (i >= shapes.length) {
        put(0, 0, 0, 0);
        continue;
      }
      final box = shapes[i].box;
      final center = place(box.center);
      put(center.dx, center.dy, box.width / 2, box.height / 2);
    }
    for (var i = 0; i < GlassBend.most; i++) {
      final shape = i < shapes.length ? shapes[i] : null;
      put(shape?.radius ?? 0, shape?.presence ?? 0, 0, 0);
    }
    _filter
      ..backdropKey = backdrop
      ..filter = ui.ImageFilter.shader(
        _shader,
        filterQuality: ui.FilterQuality.low,
      );
    addChildrenToScene(builder);
  }

  @override
  void dispose() {
    _shader.dispose();
    super.dispose();
  }
}
