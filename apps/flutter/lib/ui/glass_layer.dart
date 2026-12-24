import 'dart:async';
import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter/rendering.dart';

import '../domain/glass_tone.dart';
import 'backdrop_strip.dart';
import 'glass_look.dart';
import 'glass_mood.dart';

class GlassShape {
  const GlassShape(this.box, this.radius, {this.presence = 1, this.tone});
  final Rect box;
  final double radius, presence;
  final GlassTone? tone;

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

class ShaderSource extends ValueNotifier<ui.FragmentProgram?> {
  ShaderSource(this.asset, {this.strips = false}) : super(null);
  final String asset;
  final bool strips;
  bool _asked = false;

  void prepare() {
    if (_asked) return;
    if (!ui.ImageFilter.isShaderFilterSupported &&
        !(strips && StripLayer.used)) {
      return;
    }
    _asked = true;
    unawaited(_load());
  }

  Future<void> _load() async {
    try {
      value = await ui.FragmentProgram.fromAsset(asset);
    } on Object catch (error) {
      debugPrint('The shader $asset is unavailable. $error');
    }
  }
}

abstract final class GlassBend {
  static const most = 5;
  static final ready = ShaderSource('shaders/glass.frag', strips: true);
  static void prepare() => ready.prepare();
}

class GlassTouch {
  const GlassTouch(this.place, this.strength);
  final Offset place;
  final double strength;
}

class ScreenPlace {
  const ScreenPlace(this._screen, this._corner, this.scale);
  final Matrix4 _screen;
  final Offset _corner;
  final double scale;

  Offset at(Offset point) =>
      (MatrixUtils.transformPoint(_screen, point) - _corner) / scale;
}

abstract class BackdropShaderLayer extends StripLayer {
  BackdropShaderLayer(this.program) {
    append(_filter);
  }

  final ui.FragmentProgram program;
  final _filter = BackdropFilterLayer();
  late final _shader = program.fragmentShader();
  BackdropKey? backdrop;

  Rect? get window => null;
  List<Object?> get described;
  List<(RSuperellipse, double)> get soft => const [];
  static bool get blursItself => StripLayer.used;
  void write(ui.FragmentShader shader, ScreenPlace screen);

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
    if (StripLayer.used) return _addStrip(builder, screen, scale);
    write(_shader, ScreenPlace(screen, corner, scale));
    _filter
      ..backdropKey = backdrop
      ..filter = ui.ImageFilter.shader(
        _shader,
        filterQuality: ui.FilterQuality.low,
      );
    final cut = window;
    if (cut != null) builder.pushClipRect(cut);
    addChildrenToScene(builder);
    if (cut != null) builder.pop();
  }

  void _addStrip(ui.SceneBuilder builder, Matrix4 screen, double scale) {
    final above = <ContainerLayer>[];
    for (var at = parent; at != null; at = at.parent) {
      above.insert(0, at);
    }
    final matrix = Matrix4.identity();
    Rect? seen;
    for (var i = 0; i < above.length; i++) {
      if (_window(above[i]) case final cut?) {
        final box = MatrixUtils.transformRect(matrix, cut);
        seen = seen?.intersect(box) ?? box;
      }
      above[i].applyTransform(
        i + 1 < above.length ? above[i + 1] : this,
        matrix,
      );
    }
    if (window case final cut?) {
      final box = MatrixUtils.transformRect(screen, cut);
      seen = seen?.intersect(box) ?? box;
    }
    if (seen == null) return;
    addStrip(
      builder,
      above: above,
      screen: screen,
      area: seen,
      shader: _shader,
      described: described,
      soft: soft,
      write: (corner) => write(_shader, ScreenPlace(screen, corner, scale)),
    );
  }

  @override
  void dispose() {
    _shader.dispose();
    super.dispose();
  }
}

class BentGlassLayer extends BackdropShaderLayer {
  BentGlassLayer(super.program);

  late GlassLook look;
  late List<GlassShape> shapes;
  Offset origin = Offset.zero;
  double melt = 0;
  GlassTouch? touch;

  @override
  List<Object?> get described => [look, shapes, origin, melt, touch];

  @override
  List<(RSuperellipse, double)> get soft => [
    for (final shape in shapes)
      if (GlassLook.before(shape.tone?.blur ?? 0) * shape.presence
          case final blur when blur >= .5)
        (shape.outline(origin), blur),
  ];

  static double tapsFor(double blur) =>
      (12 + 8 * blur).clamp(1, 64).roundToDouble();

  @override
  void write(ui.FragmentShader shader, ScreenPlace screen) {
    Offset place(Offset point) => screen.at(point + origin);
    var at = 2;
    void put(double a, double b, double c, double d) {
      for (final value in [a, b, c, d]) {
        shader.setFloat(at++, value);
      }
    }

    put(screen.scale, shapes.length.toDouble(), melt, 1);
    put(look.bendShare, GlassForm.band, GlassForm.reachOfBend, GlassForm.steep);
    put(
      GlassForm.shadeDrop,
      GlassForm.shadeInside,
      GlassForm.shadeOutside,
      GlassForm.rimWidth,
    );
    final pressed = touch;
    final lit = pressed == null ? Offset.zero : place(pressed.place);
    put(lit.dx, lit.dy, 70, pressed?.strength ?? 0);
    void each(void Function(GlassShape shape) write) {
      for (var i = 0; i < GlassBend.most; i++) {
        i < shapes.length ? write(shapes[i]) : put(0, 0, 0, 0);
      }
    }

    each((shape) {
      final center = place(shape.box.center);
      put(center.dx, center.dy, shape.box.width / 2, shape.box.height / 2);
    });
    each((shape) {
      final (reach, curve) = shape.corner;
      put(shape.radius, shape.presence, reach, curve);
    });
    final tones = [
      for (final shape in shapes)
        shape.tone ?? GlassMood(look).toneFor(shape.box.shortestSide),
    ];
    each((shape) {
      final tone = tones[shapes.indexOf(shape)];
      put(tone.body, tone.gain, tone.color, math.min(tone.blur, 3));
    });
    each((shape) {
      final tone = tones[shapes.indexOf(shape)];
      put(tone.rim, tone.shine, tone.shade, tapsFor(math.min(tone.blur, 3)));
    });
  }
}
