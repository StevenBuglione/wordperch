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

  (double, double) get corner {
    if (radius <= 0) return (0, 2);
    final reach = math.min(radius * 1.5, box.shortestSide / 2);
    if (reach <= radius) return (radius, 2);
    final cut = (1 - math.sqrt1_2) * radius / reach;
    return (reach, -math.ln2 / math.log(1 - cut));
  }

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

  static Rect? _window(ContainerLayer layer) => switch (layer) {
    ClipRectLayer(:final clipRect) => clipRect,
    ClipRRectLayer(:final clipRRect) => clipRRect?.outerRect,
    ClipRSuperellipseLayer(:final clipRSuperellipse) =>
      clipRSuperellipse?.outerRect,
    ClipPathLayer(:final clipPath) => clipPath?.getBounds(),
    _ => null,
  };

  static bool _separate(ContainerLayer layer) => switch (layer) {
    OpacityLayer(:final alpha) => alpha != null && alpha > 0 && alpha < 255,
    ColorFilterLayer() || ImageFilterLayer() || ShaderMaskLayer() => true,
    _ => false,
  };

  (Matrix4, Offset) _toCanvas() {
    final chain = <ContainerLayer>[this];
    for (var at = parent; at != null; at = at.parent) {
      chain.add(at);
    }
    final matrix = Matrix4.identity();
    Rect? seen;
    var corner = Offset.zero;
    for (var i = chain.length - 1; i > 0; i--) {
      if (_window(chain[i]) case final window?) {
        final box = MatrixUtils.transformRect(matrix, window);
        seen = seen?.intersect(box) ?? box;
      }
      if (seen != null && _separate(chain[i])) {
        corner = Offset(
          math.max(0, seen.left.floorToDouble()),
          math.max(0, seen.top.floorToDouble()),
        );
      }
      chain[i].applyTransform(chain[i - 1], matrix);
    }
    return (matrix, corner);
  }

  @override
  void addToScene(ui.SceneBuilder builder) {
    final (screen, corner) = _toCanvas();
    final values = screen.storage;
    final scale = math.sqrt(values[0] * values[0] + values[1] * values[1]);
    if (scale <= 0 || !scale.isFinite) return;
    Offset place(Offset point) =>
        (MatrixUtils.transformPoint(screen, point + origin) - corner) / scale;
    var at = 2;
    void put(double a, double b, double c, double d) {
      for (final value in [a, b, c, d]) {
        _shader.setFloat(at++, value);
      }
    }

    put(look.body, look.gain, look.room, look.pale ? 1 : 0);
    put(look.bend, GlassLook.band, look.softness, look.color);
    put(look.shade, GlassLook.shadeDrop, GlassLook.shadeSpread, look.hairline);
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
      final (reach, curve) = shape?.corner ?? (0.0, 2.0);
      put(shape?.radius ?? 0, shape?.presence ?? 0, reach, curve);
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
